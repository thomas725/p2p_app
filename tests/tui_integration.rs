//! Integration tests for TUI event handling and state mutations
//!
//! These tests simulate realistic TUI usage patterns including:
//! - Tab navigation
//! - Message sending
//! - Peer connection handling
//! - Mouse capture toggling
//! - Duplicate peer prevention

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

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

#[test]
fn test_nickname_display_consistency() {
    // Test nickname display logic matches between real-time and loaded messages
    // This reproduces the nickname mismatch issue between sender and receiver

    // Simulate peer with a received nickname
    let peer_id = "12D3KooWTest123456789";
    let received_nickname = "Bob";
    let mut received_nicknames: HashMap<String, String> = HashMap::new();
    received_nicknames.insert(peer_id.to_string(), received_nickname.to_string());

    // peer_display_name should return the nickname for known peers
    let display_name = p2p_app::peer_display_name(peer_id, &HashMap::new(), &received_nicknames);
    assert_eq!(
        display_name, received_nickname,
        "Known peer should display their nickname"
    );

    // For unknown peers, should return short ID (last 8 chars)
    let unknown_peer = "12D3KooWUnknown999999";
    let unknown_display =
        p2p_app::peer_display_name(unknown_peer, &HashMap::new(), &HashMap::new());
    assert_eq!(
        unknown_display, "wn999999",
        "Unknown peer should display short ID (last 8 chars), got: {unknown_display}"
    );
}

#[test]
fn test_tui_tab_navigation() {
    let _logs: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    let state = p2p_app::tui_tabs::DynamicTabs::new();

    // Start at tab 0 (Chat)
    let initial_content = state.tab_index_to_content(0);
    assert_eq!(initial_content, p2p_app::tui_tabs::TabContent::Chat);

    // Tab navigation: simulate pressing Tab multiple times
    let mut active_tab = 0;
    let max_tabs = state.total_tab_count();

    // Press Tab -> should go to Peers
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Contacts);

    // Press Tab -> should go to Groups (no DM tabs yet)
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Groups);

    // Press Tab -> should go to Log (no DM tabs yet)
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Log);

    // Press Tab -> should go to Settings (no DM tabs yet)
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Settings);

    // Press Tab -> should go to Shares (suffix tab after Settings)
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Shares);

    // Press Tab -> should wrap back to Chat
    active_tab = (active_tab + 1) % max_tabs;
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Chat);
}

#[test]
fn test_tui_tab_navigation_backward() {
    let state = p2p_app::tui_tabs::DynamicTabs::new();
    let max_tabs = state.total_tab_count();

    // Start at tab 0 (Chat)
    let mut active_tab = 0;

    // Press Shift+Tab (backward) -> should wrap to Shares (last suffix tab)
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Shares);

    // Press Shift+Tab -> should go to Settings
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Settings);

    // Press Shift+Tab -> should go to Log
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Log);

    // Press Shift+Tab -> should go to Groups
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Groups);

    // Press Shift+Tab -> should go to Peers
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Contacts);

    // Press Shift+Tab -> should go to Chat
    active_tab = if active_tab == 0 {
        max_tabs - 1
    } else {
        active_tab - 1
    };
    let content = state.tab_index_to_content(active_tab);
    assert_eq!(content, p2p_app::tui_tabs::TabContent::Chat);
}

#[test]
fn test_tui_dm_tab_creation_on_peer_connection() {
    let mut state = p2p_app::tui_tabs::DynamicTabs::new();

    // Initially 6 tabs (Chat, Peers, Groups, Log, Settings, Shares)
    assert_eq!(state.total_tab_count(), 6);

    // Add DM tab for peer
    let peer_id = "QmPeerId123".to_string();
    let tab_idx = state.add_dm_tab(peer_id.clone());

    // Should now have 7 tabs
    assert_eq!(state.total_tab_count(), 7);

    // Tab index should point to the DM tab
    let content = state.tab_index_to_content(tab_idx);
    assert_eq!(
        content,
        p2p_app::tui_tabs::TabContent::Direct(peer_id.clone())
    );

    // Adding same peer again should return existing tab index
    let tab_idx_2 = state.add_dm_tab(peer_id);
    assert_eq!(tab_idx, tab_idx_2);
    assert_eq!(state.total_tab_count(), 7); // Still 7 tabs (deduplicated)
}

#[test]
fn test_tui_no_duplicate_peers_on_reconnect() {
    let _logs: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));

    // Simulate app state with initial peers from database
    let mut peers_list: VecDeque<p2p_app::PeerRecord> = VecDeque::new();
    peers_list.push_back(p2p_app::PeerRecord {
        peer_id: "peer1".to_string(),
        first_seen: "10:00".to_string(),
        last_seen: "10:05".to_string(),
    });
    peers_list.push_back(p2p_app::PeerRecord {
        peer_id: "peer2".to_string(),
        first_seen: "10:01".to_string(),
        last_seen: "10:06".to_string(),
    });

    // Simulate PeerConnected event for peer that's already in the list
    let peer_id = "peer1".to_string();
    let should_add = !peers_list.iter().any(|p| p.peer_id == peer_id);
    assert!(!should_add, "Peer should not be added - already in list");

    // Verify list still has exactly 2 peers
    assert_eq!(peers_list.len(), 2);

    // Simulate PeerConnected for a new peer
    let new_peer = "peer3".to_string();
    let should_add = !peers_list.iter().any(|p| p.peer_id == new_peer);
    assert!(should_add, "New peer should be added");

    if should_add {
        peers_list.push_front(p2p_app::PeerRecord {
            peer_id: new_peer,
            first_seen: "10:07".to_string(),
            last_seen: "10:07".to_string(),
        });
    }

    // Verify list now has 3 peers
    assert_eq!(peers_list.len(), 3);

    // Verify no duplicates
    let mut seen_ids = std::collections::HashSet::new();
    for p in &peers_list {
        assert!(
            seen_ids.insert(p.peer_id.clone()),
            "Found duplicate peer: {}",
            p.peer_id
        );
    }
}

#[test]
fn test_tui_message_sending_broadcast() {
    // Simulate sending a broadcast message
    let mut messages: VecDeque<p2p_app::DisplayMessage> = VecDeque::new();
    let own_nickname = "Alice".to_string();

    // User types "Hello everyone" and presses Enter
    let msg_text = "Hello everyone";
    let ts = "2024-01-01 10:00:00".to_string();
    let msg = format!("{ts} [{own_nickname}] {msg_text}");

    messages.push_back(p2p_app::DisplayMessage {
        text: msg,
        sender_peer_id: None,
    }); // None = broadcast (no specific peer)

    // Verify message was added
    assert_eq!(messages.len(), 1);

    // Verify message content
    let stored_msg = messages[0].text.clone();
    let peer_id = messages[0].sender_peer_id.clone();
    assert!(stored_msg.contains(msg_text));
    assert!(stored_msg.contains(&own_nickname));
    assert_eq!(peer_id, None);
}

#[test]
fn test_tui_message_sending_dm() {
    // Simulate sending a DM
    let mut dm_messages: HashMap<String, VecDeque<String>> = HashMap::new();
    let peer_id = "QmPeerId123".to_string();
    let own_nickname = "Alice".to_string();

    // User types "Hi there" and presses Enter
    let msg_text = "Hi there";
    let ts = "2024-01-01 10:00:00".to_string();
    let msg = format!("{ts} [{own_nickname}] {msg_text}");

    let dm_msgs = dm_messages.entry(peer_id.clone()).or_default();
    dm_msgs.push_back(msg);

    // Verify DM was added
    assert_eq!(dm_messages.len(), 1);
    assert_eq!(dm_messages[&peer_id].len(), 1);

    // Verify DM content
    let stored_msg = &dm_messages[&peer_id][0];
    assert!(stored_msg.contains(msg_text));
    assert!(stored_msg.contains(&own_nickname));
}

#[test]
fn test_tui_mouse_capture_toggle() {
    // Simulate mouse capture state
    let mut mouse_capture = true; // Default enabled
    assert!(mouse_capture);

    // Press F12 - toggle mouse capture
    mouse_capture = !mouse_capture;
    assert!(!mouse_capture);

    // Press F12 again - toggle back
    mouse_capture = !mouse_capture;
    assert!(mouse_capture);
}

#[test]
fn test_tui_scroll_state_management() {
    // Simulate scroll state
    let mut chat_scroll_offset: usize = 0;
    let mut chat_auto_scroll = true;

    // User presses Up arrow - disable auto-scroll and increment offset
    if chat_auto_scroll {
        chat_auto_scroll = false;
    }
    chat_scroll_offset = chat_scroll_offset.saturating_add(1);

    assert!(!chat_auto_scroll);
    assert_eq!(chat_scroll_offset, 1);

    // User presses Down arrow - decrement offset
    chat_scroll_offset = chat_scroll_offset.saturating_sub(1);
    assert_eq!(chat_scroll_offset, 0);

    // At offset 0, auto-scroll should be re-enabled
    if chat_scroll_offset == 0 {
        chat_auto_scroll = true;
    }
    assert!(chat_auto_scroll);
}

#[test]
fn test_tui_input_clearing_after_send() {
    use ratatui_textarea::TextArea;

    // Simulate TextArea with input
    let mut text_area = TextArea::default();
    text_area.insert_str("Hello");

    // Verify text is there
    let text: String = text_area.lines().join("\n");
    assert_eq!(text, "Hello");

    // After sending, clear the input
    text_area = TextArea::default();

    // Verify it's cleared
    let text: String = text_area.lines().join("\n");
    assert_eq!(text.trim(), "");
}

#[test]
fn test_tui_input_enabled_only_on_chat_tabs() {
    let mut dynamic_tabs = p2p_app::tui_tabs::DynamicTabs::new();

    // Chat tab should allow input
    let chat_content = dynamic_tabs.tab_index_to_content(0); // Chat tab
    assert!(chat_content.is_input_enabled());

    // Contacts tab should NOT allow input
    let peers_content = dynamic_tabs.tab_index_to_content(1); // Contacts tab
    assert!(!peers_content.is_input_enabled());

    // Add a DM tab
    let dm_tab_idx = dynamic_tabs.add_dm_tab("QmPeerId123".to_string());
    let dm_content = dynamic_tabs.tab_index_to_content(dm_tab_idx);
    assert!(dm_content.is_input_enabled()); // DM should allow input

    // Log tab should NOT allow input (Shares now sits after it, so look it up
    // by content rather than assuming it is the last tab).
    let log_idx = (0..dynamic_tabs.total_tab_count()).find(|&idx| {
        matches!(
            dynamic_tabs.tab_index_to_content(idx),
            p2p_app::tui_tabs::TabContent::Log
        )
    });
    let log_content = log_idx.map(|idx| dynamic_tabs.tab_index_to_content(idx));
    assert!(matches!(
        log_content,
        Some(p2p_app::tui_tabs::TabContent::Log)
    ));
    assert!(!log_content.expect("Log tab present").is_input_enabled());
}

#[test]
fn test_tui_message_history_bounded() {
    const MAX_MESSAGES: usize = 100;

    let mut messages: VecDeque<p2p_app::DisplayMessage> = VecDeque::new();

    // Add more messages than the limit
    for i in 0..150 {
        messages.push_back(p2p_app::DisplayMessage {
            text: format!("message {i}"),
            sender_peer_id: None,
        });

        // Maintain the limit
        if messages.len() > MAX_MESSAGES {
            messages.pop_front();
        }
    }

    // Verify we have exactly MAX_MESSAGES
    assert_eq!(messages.len(), MAX_MESSAGES);

    // Verify oldest messages were removed
    let first_msg = &messages[0].text;
    assert!(first_msg.contains("message 50")); // First message should be around 50
}

#[test]
fn test_tui_dm_history_per_peer_bounded() {
    const MAX_DM_HISTORY: usize = 50;

    let mut dm_messages: HashMap<String, VecDeque<String>> = HashMap::new();
    let peer_id = "peer1".to_string();

    // Add more DM messages than the limit
    for i in 0..100 {
        let dm_msgs = dm_messages.entry(peer_id.clone()).or_default();
        dm_msgs.push_back(format!("dm {i}"));

        // Maintain the limit per peer
        if dm_msgs.len() > MAX_DM_HISTORY {
            dm_msgs.pop_front();
        }
    }

    // Verify we have exactly MAX_DM_HISTORY for this peer
    assert_eq!(dm_messages[&peer_id].len(), MAX_DM_HISTORY);

    // Verify oldest DMs were removed
    assert!(dm_messages[&peer_id][0].contains("dm 50"));
}

#[test]
fn test_tui_whitespace_message_not_sent() {
    // Simulate the check before sending a message
    let text = "   \n  \t  ".to_string();

    // Message should not be sent if only whitespace
    let should_send = !text.trim().is_empty();
    assert!(!should_send);

    // Non-whitespace message should be sent
    let text = "   Hello   ".to_string();
    let should_send = !text.trim().is_empty();
    assert!(should_send);
}

#[test]
fn test_tui_peer_display_limit() {
    const MAX_PEERS: usize = 10000;

    let mut peers: VecDeque<p2p_app::PeerRecord> = VecDeque::new();

    // Try to add more peers than the limit
    for i in 0..MAX_PEERS + 100 {
        if peers.len() < MAX_PEERS {
            peers.push_back(p2p_app::PeerRecord {
                peer_id: format!("peer{i}"),
                first_seen: "time1".to_string(),
                last_seen: "time2".to_string(),
            });
        }
    }

    // Verify we have exactly MAX_PEERS
    assert_eq!(peers.len(), MAX_PEERS);
}

#[test]
fn test_tui_peer_deduplication_with_limit() {
    const MAX_PEERS: usize = 10000;

    // Simulate loading peers from database with many duplicates
    let mut peers: VecDeque<p2p_app::PeerRecord> = VecDeque::new();
    let mut seen_ids = std::collections::HashSet::new();

    // Simulate database entries: peer1 appears 5 times, peer2 appears 3 times, etc.
    let db_entries = vec![
        ("peer1", "2024-01-01", "2024-01-05"),
        ("peer1", "2024-01-02", "2024-01-04"), // duplicate - should skip
        ("peer2", "2024-01-01", "2024-01-03"),
        ("peer1", "2024-01-03", "2024-01-06"), // duplicate - should skip
        ("peer3", "2024-01-01", "2024-01-02"),
        ("peer2", "2024-01-02", "2024-01-04"), // duplicate - should skip
        ("peer4", "2024-01-01", "2024-01-01"),
    ];

    // Deduplicate first, then apply limit
    for (id, first_seen, last_seen) in db_entries {
        if !seen_ids.insert(id.to_string()) {
            continue; // Skip duplicates
        }

        if peers.len() >= MAX_PEERS {
            break;
        }

        peers.push_back(p2p_app::PeerRecord {
            peer_id: id.to_string(),
            first_seen: first_seen.to_string(),
            last_seen: last_seen.to_string(),
        });
    }

    // Should have 4 unique peers (peer1, peer2, peer3, peer4)
    assert_eq!(peers.len(), 4);
    assert_eq!(seen_ids.len(), 4);

    // Verify all are unique
    let mut unique_check = std::collections::HashSet::new();
    for id in &peers {
        assert!(
            unique_check.insert(id.clone()),
            "Found duplicate peer: {id}"
        );
    }
}

#[test]
fn test_tui_peer_info_tab_usage_simulation() {
    // Story: user opens Peer Info for two peers, reopens one (dedup),
    // closes one, and tab navigation/content remains consistent.
    let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
    let base = tabs.total_tab_count();
    let prefix = p2p_app::tui_tabs::FIXED_TAB_COUNT;

    let idx_a = tabs.add_peer_info_tab("peer-a".to_string());
    let idx_b = tabs.add_peer_info_tab("peer-b".to_string());
    assert_eq!(idx_a, prefix);
    assert_eq!(idx_b, prefix + 1);
    assert_eq!(tabs.peer_info_tab_count(), 2);
    assert_eq!(tabs.total_tab_count(), base + 2);

    // Reopen peer-a: dedup, same index, no extra tab.
    let idx_a_again = tabs.add_peer_info_tab("peer-a".to_string());
    assert_eq!(idx_a_again, idx_a);
    assert_eq!(tabs.peer_info_tab_count(), 2);

    assert_eq!(
        tabs.tab_index_to_content(idx_a),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-a".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(idx_b),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-b".to_string())
    );

    // Close peer-a: peer-b shifts left into peer-a's old slot.
    let removed = tabs.remove_peer_info_tab("peer-a");
    assert_eq!(removed, Some(idx_a));
    assert_eq!(tabs.peer_info_tab_count(), 1);
    assert_eq!(tabs.total_tab_count(), base + 1);
    assert_eq!(
        tabs.tab_index_to_content(idx_a),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-b".to_string())
    );

    // Closing unknown peer is a no-op.
    assert_eq!(tabs.remove_peer_info_tab("missing"), None);
    assert_eq!(tabs.peer_info_tab_count(), 1);
}

#[test]
fn test_tui_mixed_tab_session_simulation() {
    // Simulates a realistic session: user opens DMs and Peer Info tabs, navigates
    // around them, closes one, and the visible tab model stays coherent.
    let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
    let base = tabs.total_tab_count();
    assert_eq!(base, 6);

    // Two peers connect during the session -> two DM tabs.
    let dm_a = tabs.add_dm_tab("peer-a".to_string());
    let dm_b = tabs.add_dm_tab("peer-b".to_string());
    assert_eq!(dm_a, p2p_app::tui_tabs::FIXED_TAB_COUNT);
    assert_eq!(dm_b, p2p_app::tui_tabs::FIXED_TAB_COUNT + 1);
    assert_eq!(
        tabs.tab_index_to_content(dm_a),
        p2p_app::tui_tabs::TabContent::Direct("peer-a".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(dm_b),
        p2p_app::tui_tabs::TabContent::Direct("peer-b".to_string())
    );

    // User inspects peer-a, then peer-b: Peer Info tabs are inserted after DMs.
    let info_a = tabs.add_peer_info_tab("peer-a".to_string());
    let info_b = tabs.add_peer_info_tab("peer-b".to_string());
    assert_eq!(info_a, p2p_app::tui_tabs::FIXED_TAB_COUNT + 2);
    assert_eq!(info_b, p2p_app::tui_tabs::FIXED_TAB_COUNT + 3);

    // Re-opening an existing DM/Info tab is idempotent (no duplicate tab).
    assert_eq!(tabs.add_dm_tab("peer-a".to_string()), dm_a);
    assert_eq!(tabs.add_peer_info_tab("peer-b".to_string()), info_b);
    assert_eq!(tabs.total_tab_count(), base + 4);

    // Forward navigation visits every tab exactly once and wraps to Chat.
    let mut active = 0usize;
    let mut seen = Vec::new();
    for _ in 0..tabs.total_tab_count() {
        seen.push(tabs.tab_index_to_content(active));
        active = (active + 1) % tabs.total_tab_count();
    }
    assert_eq!(seen.first(), Some(&p2p_app::tui_tabs::TabContent::Chat));
    assert_eq!(seen.last(), Some(&p2p_app::tui_tabs::TabContent::Shares));
    assert!(seen.contains(&p2p_app::tui_tabs::TabContent::Direct("peer-a".to_string())));
    assert!(seen.contains(&p2p_app::tui_tabs::TabContent::Direct("peer-b".to_string())));
    assert!(seen.contains(&p2p_app::tui_tabs::TabContent::PeerInfo(
        "peer-a".to_string()
    )));
    assert!(seen.contains(&p2p_app::tui_tabs::TabContent::PeerInfo(
        "peer-b".to_string()
    )));
    assert_eq!(active, 0, "forward navigation wraps back to Chat");

    // User closes peer-a DM while peer-b DM and both info tabs remain.
    let removed = tabs.remove_dm_tab("peer-a");
    assert_eq!(removed, Some(dm_a));
    assert_eq!(tabs.total_tab_count(), base + 3);
    assert_eq!(
        tabs.tab_index_to_content(dm_a),
        p2p_app::tui_tabs::TabContent::Direct("peer-b".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(dm_a + 1),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-a".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(dm_a + 2),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-b".to_string())
    );

    // Closing the remaining DM keeps suffix/fixed tabs reachable at the end.
    let removed_b = tabs.remove_dm_tab("peer-b");
    assert_eq!(removed_b, Some(dm_a));
    assert_eq!(
        tabs.tab_index_to_content(tabs.total_tab_count() - 2),
        p2p_app::tui_tabs::TabContent::Settings
    );
    assert_eq!(
        tabs.tab_index_to_content(tabs.total_tab_count() - 1),
        p2p_app::tui_tabs::TabContent::Shares
    );
}

#[test]
fn test_tui_contacts_search_sort_peerinfo_simulation() {
    // Simulates a realistic Contacts-tab session: filter the roster by a
    // search query, re-sort, open a peer's PeerInfo, then close it again.
    // Exercises the Rust-owned contact matching/sort and DynamicTabs invariants
    // that back the Contacts/PeerInfo flows without a live network.
    use p2p_app::contacts::{
        ContactDevice, ContactRow, contact_matches_fields, sort_canonical_rows,
    };

    fn row(contact_id: &str, display_name: &str, peer_id: &str) -> ContactRow {
        ContactRow {
            contact_id: contact_id.to_string(),
            is_user: true,
            display_name: display_name.to_string(),
            device_count: 1,
            device_rows: vec![ContactDevice {
                peer_id: peer_id.to_string(),
                display_name: display_name.to_string(),
                first_seen: "2024-01-01 00:00:00".to_string(),
                last_seen: "2024-01-01 00:00:00".to_string(),
                received_nickname: None,
                local_nickname: None,
            }],
            first_seen: "2024-01-01 00:00:00".to_string(),
            last_seen: "2024-01-01 00:00:00".to_string(),
            dm_count: 0,
            broadcast_sent_to_peer: 0,
        }
    }

    // Roster contains two contacts; user types "alpha" in the search box.
    let mut rows = vec![
        row("b", "Beta", "peer-beta"),
        row("a", "Alpha", "peer-alpha"),
    ];
    rows.retain(|r| {
        contact_matches_fields(
            "alpha",
            &r.contact_id,
            &r.display_name,
            r.device_rows.iter().map(|d| d.peer_id.as_str()),
            r.device_rows.iter().map(|d| d.display_name.as_str()),
        )
    });
    let _ = sort_canonical_rows(&mut rows, 0, true);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].contact_id, "a");

    let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
    let base = tabs.total_tab_count();
    assert_eq!(base, 6);

    // Two peers connect during the session.
    let dm_a = tabs.add_dm_tab("peer-alpha".to_string());
    let _dm_b = tabs.add_dm_tab("peer-beta".to_string());
    assert_eq!(tabs.total_tab_count(), base + 2);

    // User opens Peer Info for peer-alpha (transient tab, dedup by peer id).
    let info_a = tabs.add_peer_info_tab("peer-alpha".to_string());
    assert_eq!(info_a, p2p_app::tui_tabs::FIXED_TAB_COUNT + 2);
    assert_eq!(
        tabs.tab_index_to_content(info_a),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-alpha".to_string())
    );

    // Re-opening the same peer's info is idempotent.
    assert_eq!(tabs.add_peer_info_tab("peer-alpha".to_string()), info_a);
    assert_eq!(tabs.total_tab_count(), base + 3);

    // Peer-beta gets its own info tab.
    let info_b = tabs.add_peer_info_tab("peer-beta".to_string());
    assert_eq!(info_b, p2p_app::tui_tabs::FIXED_TAB_COUNT + 3);
    assert_eq!(tabs.total_tab_count(), base + 4);

    // User closes peer-alpha's info tab; peer-beta's info + both DMs remain.
    let removed = tabs.remove_peer_info_tab("peer-alpha");
    assert_eq!(removed, Some(info_a));
    assert_eq!(tabs.total_tab_count(), base + 3);

    // Peer-alpha DM tab is still reachable and peer-beta info follows.
    assert_eq!(
        tabs.tab_index_to_content(dm_a),
        p2p_app::tui_tabs::TabContent::Direct("peer-alpha".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(dm_a + 1),
        p2p_app::tui_tabs::TabContent::Direct("peer-beta".to_string())
    );
    assert_eq!(
        tabs.tab_index_to_content(dm_a + 2),
        p2p_app::tui_tabs::TabContent::PeerInfo("peer-beta".to_string())
    );

    // Closing the last info tab leaves DMs + fixed tabs intact.
    let removed_b = tabs.remove_peer_info_tab("peer-beta");
    assert!(removed_b.is_some());
    assert_eq!(tabs.total_tab_count(), base + 2);
    assert_eq!(
        tabs.tab_index_to_content(tabs.total_tab_count() - 2),
        p2p_app::tui_tabs::TabContent::Settings
    );
    assert_eq!(
        tabs.tab_index_to_content(tabs.total_tab_count() - 1),
        p2p_app::tui_tabs::TabContent::Shares
    );
}

#[test]
fn test_tui_reply_transcript_includes_sender_quote_and_body() {
    // Simulates the user story "Copy transcript includes sender, quoted reply..."
    // using the same canonical formatter the TUI uses for live and reloaded rows.
    let local: HashMap<String, String> = HashMap::new();
    let received = HashMap::from([("peer-1".to_string(), "Alice".to_string())]);
    let sender = p2p_app::transcript::sender_tag(None, Some("peer-1"), &local, &received, "Me");
    let reply =
        p2p_app::reply::ReplyRef::new("m-old".to_string(), "Me".to_string(), "original line");
    let line = p2p_app::transcript::render("12:00", None, &sender, "reply body", Some(&reply));

    assert_eq!(line, "↳ Me: original line\n12:00 [Alice] reply body");
    // Idempotent: rendering the same inputs yields the same transcript.
    let line2 = p2p_app::transcript::render("12:00", None, &sender, "reply body", Some(&reply));
    assert_eq!(line, line2);
}
