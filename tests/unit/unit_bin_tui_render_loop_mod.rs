use super::*;
use crate::tui::state::AppState;
use p2p_app::{DisplayMessage, PeerRecord, tui_tabs::TabContent};
use serial_test::serial;
use std::collections::{HashMap, VecDeque};

fn app_state() -> AppState {
    AppState::new(
        "topic".to_string(),
        "TestUser".to_string(),
        "local-peer".to_string(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        crate::tui::state::InitialStateData::default(),
    )
}

#[test]
fn test_app_state_to_render_state_defaults() {
    let state = app_state();
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.tab_titles.len(), 6); // Chat, Peers, Groups, Log, Settings, Shares
    assert_eq!(rs.active_tab, 0);
    assert_eq!(rs.messages.len(), 0);
    assert_eq!(rs.peers.len(), 0);
    assert_eq!(rs.input_text, "");
    assert!(!rs.is_editing_nickname());
    assert_eq!(rs.network_size, "Small");
    assert_eq!(rs.connected_device_ids.len(), 0);
    assert!(rs.mouse_capture);
    assert_eq!(rs.popup, None);
    assert_eq!(rs.chat_scroll_offset, 0);
    assert!(rs.auto_scroll.chat);
    assert_eq!(rs.peer_selection, 0);
}

#[test]
fn test_app_state_to_render_state_connected_device_ids() {
    let mut state = app_state();
    state.peers.push_back(p2p_app::PeerRecord {
        peer_id: "connected-peer".to_string(),
        first_seen: "x".to_string(),
        last_seen: "y".to_string(),
    });
    state.peers.push_back(p2p_app::PeerRecord {
        peer_id: "disconnected-peer".to_string(),
        first_seen: "x".to_string(),
        last_seen: "y".to_string(),
    });
    state
        .connected
        .on_peer_connected("connected-peer".to_string());

    let rs = app_state_to_render_state(&state);
    assert!(rs.connected_device_ids.contains("connected-peer"));
    assert!(!rs.connected_device_ids.contains("disconnected-peer"));
    assert_eq!(rs.peers.len(), 2);
}

#[test]
fn test_app_state_to_render_state_network_size_follows_connections() {
    let mut state = app_state();
    assert_eq!(app_state_to_render_state(&state).network_size, "Small");

    for idx in 0..4 {
        state.connected.on_peer_connected(format!("peer-{idx}"));
    }
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.connected_device_ids.len(), 4);
    assert_eq!(rs.network_size, "Medium");

    for idx in 4..16 {
        state.connected.on_peer_connected(format!("peer-{idx}"));
    }
    assert_eq!(app_state_to_render_state(&state).network_size, "Large");

    for idx in 4..16 {
        state
            .connected
            .on_peer_disconnected(&format!("peer-{idx}"), 1.0);
    }
    assert_eq!(app_state_to_render_state(&state).network_size, "Medium");

    for idx in 0..4 {
        state
            .connected
            .on_peer_disconnected(&format!("peer-{idx}"), 2.0);
    }
    assert_eq!(app_state_to_render_state(&state).network_size, "Small");
}

#[test]
fn test_app_state_to_render_state_last_disconnection() {
    let mut state = app_state();
    state.connected.on_peer_connected("p1".to_string());
    state.connected.on_peer_disconnected("p1", 1234.0);

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.connected_device_ids.len(), 0);
    assert_eq!(rs.last_connection_peer.as_deref(), Some("p1"));
    assert_eq!(rs.last_connection_lost, Some(1234.0));
}

#[test]
fn test_app_state_to_render_state_messages() {
    let mut state = app_state();
    state.messages.push_back(DisplayMessage {
        text: "hello".to_string(),
        sender_peer_id: Some("p1".to_string()),
    });
    state.messages.push_back(DisplayMessage {
        text: "world".to_string(),
        sender_peer_id: None,
    });
    state.message_ids.push_back(Some("m1".to_string()));
    state.message_ids.push_back(Some("m2".to_string()));

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.messages.len(), 2);
    assert_eq!(rs.messages[0], "hello");
    assert_eq!(rs.messages[1], "world");
    assert_eq!(rs.message_ids.len(), 2);
}

#[test]
fn test_app_state_to_render_state_message_selection_index() {
    let mut state = app_state();
    state.messages.push_back(DisplayMessage {
        text: "older".to_string(),
        sender_peer_id: Some("p1".to_string()),
    });
    state.messages.push_back(DisplayMessage {
        text: "newer".to_string(),
        sender_peer_id: Some("p1".to_string()),
    });
    state.message_ids.push_back(Some("m1".to_string()));
    state.message_ids.push_back(Some("m2".to_string()));
    assert!(state.select_message(&TabContent::Chat, 0));

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.message_selection_index, Some(0));

    state.clear_message_selection(&TabContent::Chat);
    assert_eq!(
        app_state_to_render_state(&state).message_selection_index,
        None
    );
}

#[test]
fn test_app_state_to_render_state_peers() {
    let mut state = app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "p1".into(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-02 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "p2".into(),
        first_seen: "2024-01-03 12:00:00".into(),
        last_seen: "2024-01-04 12:00:00".into(),
    });
    state.peer_selection = 1;
    state.concurrent_peers = 5;
    state.connected.on_peer_connected("p1".into());
    state.connected.on_peer_connected("p2".into());

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.peers.len(), 2);
    assert_eq!(rs.peers[0].peer_id, "p1");
    assert_eq!(rs.peer_selection, 1);
    // connected peer count reflects the connected-peer set, not the raw connection counter.
    assert_eq!(rs.connected_device_ids.len(), 2);
}

#[test]
fn test_app_state_to_render_state_carries_unfiltered_contacts() {
    let mut state = app_state();
    let devices = [p2p_app::contacts::ContactDeviceInput {
        peer_id: "p1".to_string(),
        first_seen: "2024-01-01 12:00:00".to_string(),
        last_seen: "2024-01-02 12:00:00".to_string(),
        received_nickname: Some("Peer One".to_string()),
        local_nickname: None,
    }];
    state.contacts_all = p2p_app::contacts::build_contact_rows(
        &devices,
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
    );
    // A Contacts search only narrows `contacts`; Peer Info reads `contacts_all`.
    state.contacts.clear();
    state.contact_search = "no-match".to_string();

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.contacts_all.len(), 1);
    assert_eq!(rs.contacts_all[0].contact_id, "p1");
    assert_eq!(rs.contacts.len(), 0);
    assert_eq!(rs.contact_search_total, Some(1));
}

#[test]
fn test_app_state_to_render_state_dm_messages() {
    let mut state = app_state();
    state
        .dm_messages
        .insert("peer-a".to_string(), VecDeque::from(["dm msg".to_string()]));
    state.dm_message_ids.insert(
        "peer-a".to_string(),
        VecDeque::from([Some("dm1".to_string())]),
    );
    state
        .dm_scroll_state
        .insert("peer-a".to_string(), (2, true));
    state
        .dm_broadcast_scroll_state
        .insert("peer-a".to_string(), (1, false));

    let rs = app_state_to_render_state(&state);
    assert!(rs.dm_messages.contains_key("peer-a"));
    assert_eq!(rs.dm_messages["peer-a"][0], "dm msg");
    assert!(rs.dm_message_ids.contains_key("peer-a"));
    assert_eq!(rs.dm_scroll_state.get("peer-a"), Some(&(2, true)));
    assert_eq!(
        rs.dm_broadcast_scroll_state.get("peer-a"),
        Some(&(1, false))
    );
}

#[test]
fn test_app_state_to_render_state_input_text() {
    let mut state = app_state();
    let mut ta = ratatui_textarea::TextArea::default();
    ta.insert_str("hello\nworld");
    state.chat_input = ta;
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.input_text, "hello\nworld");
}

#[test]
fn test_app_state_to_render_state_editing_nickname() {
    let mut state = app_state();
    state.input_mode = p2p_app::InputMode::EditingNickname;
    state.editing_nickname_peer = Some("peer-edit".to_string());
    let rs = app_state_to_render_state(&state);
    assert!(rs.is_editing_nickname());
    assert!(!rs.is_editing_local_nickname());
    assert_eq!(rs.nickname_device_id, "peer-edit");

    // The local-nickname flavor carries the same target but a distinct mode, so
    // the input-section title reads "Local Nickname" instead of "Edit Nickname".
    state.input_mode = p2p_app::InputMode::EditingLocalNickname;
    let rs = app_state_to_render_state(&state);
    assert!(rs.is_editing_nickname());
    assert!(rs.is_editing_local_nickname());
    assert_eq!(rs.nickname_device_id, "peer-edit");
}

#[test]
fn test_app_state_to_render_state_popup() {
    let mut state = app_state();
    state.popup = Some("popup text".to_string());
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.popup, Some("popup text".to_string()));
}

#[test]
fn test_app_state_to_render_state_scroll_and_selection() {
    let mut state = app_state();
    state.chat_scroll_offset = 10;
    state.auto_scroll.chat = false;
    state.env.mouse_capture = false;

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.chat_scroll_offset, 10);
    assert!(!rs.auto_scroll.chat);
    assert!(!rs.mouse_capture);
}

#[test]
fn test_app_state_to_render_state_broadcast_receipts() {
    let mut state = app_state();
    let mut inner = HashMap::new();
    inner.insert("p1".to_string(), 100.0);
    state.broadcast_receipts.insert("msg-1".to_string(), inner);
    state
        .dm_receipts
        .insert("dm-1".to_string(), ("p2".to_string(), 200.0));

    let rs = app_state_to_render_state(&state);
    assert!(rs.broadcast_receipts.contains_key("msg-1"));
    assert_eq!(rs.dm_receipts.get("dm-1"), Some(&("p2".to_string(), 200.0)));
}

#[test]
#[serial]
fn test_app_state_to_render_state_log_messages() {
    p2p_app::clear_tui_logs();
    p2p_app::init_logging();
    p2p_app::push_log("log line one");
    p2p_app::push_log("log line two");

    let state = app_state();
    let rs = app_state_to_render_state(&state);
    assert!(
        rs.log_messages
            .iter()
            .any(|line| line.contains("log line one"))
    );
    assert!(
        rs.log_messages
            .iter()
            .any(|line| line.contains("log line two"))
    );
}

#[test]
#[serial]
fn test_device_binding_prompt_renders_and_wins_over_popup() {
    let mut state = app_state();
    state.popup = Some("receipt detail".to_string());
    assert_eq!(
        super::popup::render_popup_text(&state).as_deref(),
        Some("receipt detail")
    );

    // An active device-binding prompt replaces any ad-hoc popup text.
    state.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: "12D3Koooprompt-peer".to_string(),
        device_pubkey: vec![1, 2, 3],
    });
    let text = super::popup::render_popup_text(&state).expect("prompt text");
    let expected = p2p_app::get_peer_display_name_or_short("12D3Koooprompt-peer");
    assert!(text.contains("Link device to my account?"));
    assert!(text.contains(&format!(
        "Allow {expected} to join your account as a device?"
    )));
    assert!(text.contains("Accept with 'a'"));
    assert!(!text.contains("12D3Koooprompt-peer"));
    // app_state_to_render_state surfaces the same prompt text.
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.popup.as_deref(), Some(text.as_str()));
}

#[test]
#[serial]
fn test_device_binding_prompt_shows_resolved_peer_name() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("binding-prompt.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let peer_id = "12D3KooWBindingPromptPeer";
    p2p_app::peers::save_peer(peer_id, &[]).unwrap();
    p2p_app::nickname::set_peer_local_nickname(peer_id, "Alice").unwrap();

    let mut state = app_state();
    state.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: peer_id.to_string(),
        device_pubkey: vec![1, 2, 3],
    });
    let text = super::popup::render_popup_text(&state).expect("prompt text");
    assert!(text.contains("Allow Alice ("));
    assert!(!text.contains(peer_id));

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
fn test_friend_request_prompt_renders_and_ranks_below_device_binding() {
    let mut state = app_state();
    state.popup = Some("ad-hoc".to_string());
    state.group_leave_prompt = Some(crate::tui::state::GroupLeavePrompt {
        group_id: "g-1".to_string(),
        display_name: "Team Rocket".to_string(),
    });
    let notice = "Friend request from Alice (eer) — claimed account 12D3KooWaccount (unverified)\n\
                  \nAdd Alice to your contacts?"
        .to_string();
    state.friend_request_prompt = Some(crate::tui::state::FriendRequestPrompt {
        request_id: "req-1".to_string(),
        device_id: "12D3Koooprompt-peer".to_string(),
        display_label: Some("Alice".to_string()),
        notice: notice.clone(),
    });

    // The signed invite outranks an ad-hoc popup and the group-leave prompt,
    // shows Rust's exact notice (including the unverified account hint and the
    // consent question) and only adds terminal key hints.
    let text = super::popup::render_popup_text(&state).expect("friend prompt text");
    assert!(text.contains(&notice));
    assert!(text.contains("claimed account 12D3KooWaccount (unverified)"));
    assert!(text.contains("Add Alice to your contacts?"));
    assert!(text.contains("Accept with 'a'"));
    assert!(!text.contains("ad-hoc"));
    assert!(!text.contains("Leave group"));
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.popup.as_deref(), Some(text.as_str()));

    // A device-binding intro still outranks the friend prompt.
    state.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: "12D3Koooprompt-peer".to_string(),
        device_pubkey: vec![1],
    });
    let text = super::popup::render_popup_text(&state).expect("device prompt wins");
    assert!(text.contains("Link device to my account?"));
    assert!(text.contains("Accept with 'a'"));
    assert!(!text.contains("Friend request from Alice"));
}

#[test]
fn test_group_leave_prompt_renders_and_ranks_below_device_binding() {
    let mut state = app_state();
    state.popup = Some("ad-hoc".to_string());
    state.group_leave_prompt = Some(crate::tui::state::GroupLeavePrompt {
        group_id: "g-1".to_string(),
        display_name: "Team Rocket".to_string(),
    });

    // The confirmation outranks an ad-hoc popup and spells out the stakes.
    let text = super::popup::render_popup_text(&state).expect("leave prompt text");
    assert!(text.contains("Leave group \"Team Rocket\"?"));
    assert!(text.contains("deletes the group and its history from this device"));
    assert!(text.contains("Confirm with y/Enter"));
    assert!(text.contains("n/Esc"));
    assert!(!text.contains("ad-hoc"));
    // app_state_to_render_state surfaces the same prompt text.
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.popup.as_deref(), Some(text.as_str()));

    // An incoming device-binding intro still outranks the leave prompt.
    state.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: "12D3Koooprompt-peer".to_string(),
        device_pubkey: vec![1],
    });
    let text = super::popup::render_popup_text(&state).expect("device prompt wins");
    assert!(text.contains("Link device to my account?"));
    assert!(!text.contains("Leave group"));
}

#[test]
fn test_share_delete_prompt_renders_cancel_hint() {
    let mut state = app_state();
    state.share_delete_prompt = Some(crate::tui::state::ShareDeletePrompt {
        share_id: "share-1".to_string(),
        name: "Docs".to_string(),
    });

    let text = super::popup::render_popup_text(&state).expect("share delete prompt text");
    assert!(text.contains("Delete share \"Docs\"?"));
    assert!(text.contains("removes the share, its entries and grants from this device"));
    assert!(text.contains("Confirm with y/Enter"));
    assert!(text.contains("n/Esc"));
}

#[test]
fn test_share_symlink_override_prompt_renders_cancel_hint() {
    let mut state = app_state();
    state.share_symlink_override_prompt = Some(crate::tui::state::ShareSymlinkOverridePrompt {
        share_id: "share-1".to_string(),
        source: "/tmp/link.txt".to_string(),
    });

    let text = super::popup::render_popup_text(&state).expect("symlink prompt text");
    assert!(text.contains("Allow symlinks for this file?"));
    assert!(text.contains("/tmp/link.txt"));
    assert!(text.contains("Confirm with y/Enter"));
    assert!(text.contains("n/Esc"));
}

#[test]
fn test_share_delete_prompt_ranks_below_delete_message_prompt() {
    let mut state = app_state();
    state.share_delete_prompt = Some(crate::tui::state::ShareDeletePrompt {
        share_id: "share-1".to_string(),
        name: "Docs".to_string(),
    });
    state.share_symlink_override_prompt = Some(crate::tui::state::ShareSymlinkOverridePrompt {
        share_id: "share-2".to_string(),
        source: "/tmp/link.txt".to_string(),
    });

    // Share delete outranks the symlink override prompt.
    let text = super::popup::render_popup_text(&state).expect("share delete prompt text");
    assert!(text.contains("Delete share \"Docs\"?"));
    assert!(!text.contains("Allow symlinks for this file?"));

    // A local message delete prompt still outranks share deletion.
    state.delete_message_prompt = Some(crate::tui::state::DeleteMessagePrompt {
        message_id: 7,
        is_group: false,
        preview: "delete me".to_string(),
        tab_content: p2p_app::tui_tabs::TabContent::Chat,
    });
    let text = super::popup::render_popup_text(&state).expect("delete prompt wins");
    assert!(text.contains("Delete message?"));
    assert!(text.contains("delete me"));
    assert!(!text.contains("Delete share \"Docs\"?"));
}

#[test]
fn test_delete_prompt_renders_and_ranks_below_group_leave() {
    let mut state = app_state();
    state.popup = Some("ad-hoc".to_string());
    state.call_session = Some(p2p_app::CallSession::incoming("call-1", "bob-d1"));
    state.delete_message_prompt = Some(crate::tui::state::DeleteMessagePrompt {
        message_id: 7,
        is_group: false,
        preview: "delete me".to_string(),
        tab_content: p2p_app::tui_tabs::TabContent::Chat,
    });

    // Local deletion outranks the call overlay and ad-hoc popup.
    let text = super::popup::render_popup_text(&state).expect("delete prompt text");
    assert!(text.contains("Delete message?"));
    assert!(text.contains("delete me"));
    assert!(text.contains("only on this device"));
    assert!(text.contains("Confirm with y/Enter"));
    assert!(text.contains("n/Esc"));
    assert!(!text.contains("Incoming call from"));
    assert!(!text.contains("ad-hoc"));
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.popup.as_deref(), Some(text.as_str()));

    // Group leave still wins while its prompt is armed.
    state.group_leave_prompt = Some(crate::tui::state::GroupLeavePrompt {
        group_id: "g-1".to_string(),
        display_name: "Team".to_string(),
    });
    let text = super::popup::render_popup_text(&state).expect("leave prompt wins");
    assert!(text.contains("Leave group \"Team\"?"));
    assert!(!text.contains("Delete this sent message"));
}

#[test]
fn test_call_overlay_renders_each_state() {
    for (state, expected) in [
        (p2p_app::CallState::Ringing, "Incoming call from"),
        (p2p_app::CallState::Calling, "Calling"),
        (p2p_app::CallState::InCall, "In call with"),
    ] {
        let mut s = app_state();
        s.call_session = Some(p2p_app::CallSession {
            call_id: "call-1".to_string(),
            device_id: "bob-d1".to_string(),
            state,
        });
        let text = super::popup::call_overlay_text(&s).expect("overlay text");
        assert!(text.contains(expected), "{text}");
    }
    // A settled session renders no overlay.
    let mut s = app_state();
    s.call_session = Some(p2p_app::CallSession {
        call_id: "call-1".to_string(),
        device_id: "bob-d1".to_string(),
        state: p2p_app::CallState::Ended,
    });
    assert_eq!(super::popup::call_overlay_text(&s), None);
}

#[test]
fn test_render_popup_text_call_overlay_beats_popup_and_loses_to_device_prompt() {
    let mut state = app_state();
    state.call_session = Some(p2p_app::CallSession::incoming("call-1", "bob-d1"));
    state.popup = Some("ad-hoc".to_string());
    let text = super::popup::render_popup_text(&state).expect("overlay wins over popup");
    assert!(text.contains("Incoming call from"));
    assert!(!text.contains("ad-hoc"));

    // The device-binding prompt outranks the call overlay.
    state.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: "12D3Koooprompt-peer".to_string(),
        device_pubkey: vec![1],
    });
    let text = super::popup::render_popup_text(&state).expect("prompt wins over overlay");
    assert!(text.contains("Link device to my account?"));
    assert!(!text.contains("Incoming call from"));

    // app_state_to_render_state surfaces the same overlay text.
    let mut idle = app_state();
    idle.call_session = Some(p2p_app::CallSession::incoming("call-1", "bob-d1"));
    let rs = app_state_to_render_state(&idle);
    assert!(
        rs.popup
            .as_deref()
            .is_some_and(|t| t.contains("Incoming call from"))
    );
}

#[test]
fn test_app_state_to_render_state_own_user_identity() {
    let mut state = app_state();
    assert_eq!(app_state_to_render_state(&state).own_user_id, None);
    assert_eq!(app_state_to_render_state(&state).own_user_devices.len(), 0);

    state.own_user_id = Some("user-abc".to_string());
    state.own_user_devices = vec![("dev-1".to_string(), "2026-09-25 10:00:00".to_string())];
    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.own_user_id.as_deref(), Some("user-abc"));
    assert_eq!(
        rs.own_user_devices,
        vec![("dev-1".to_string(), "2026-09-25 10:00:00".to_string())]
    );
}

#[test]
fn test_app_state_to_render_state_network_peers() {
    let mut state = app_state();
    state.network_peers = vec![p2p_app::network_config::NetworkPeer {
        id: 7,
        kind: "relay".to_string(),
        multiaddr: "/ip4/5.6.7.8/tcp/4001/p2p/relay".to_string(),
        created_at: "2026-11-08 12:00:00".to_string(),
    }];
    state.network_peer_selection = 0;
    state.network_peer_kind = Some(p2p_app::network_config::NetworkPeerKind::Relay);
    state.input_mode = p2p_app::InputMode::AddingNetworkPeer;

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.network_peers.len(), 1);
    assert_eq!(rs.network_peers[0].id, 7);
    assert_eq!(rs.network_peer_selection, 0);
    assert_eq!(rs.network_peer_kind.as_deref(), Some("relay"));
    assert!(rs.is_adding_network_peer());
}

#[test]
fn test_app_state_to_render_state_projected_discovered_shares() {
    use p2p_app::shares::{DiscoveredShare, ShareKind, ShareOffer};

    fn offer(id: &str, name: &str, revision: u64) -> ShareOffer {
        ShareOffer {
            share_id: id.to_string(),
            name: name.to_string(),
            kind: ShareKind::Private,
            revision,
            public_write: false,
            owner_user_id: None,
        }
    }

    let mut state = app_state();
    assert_eq!(
        app_state_to_render_state(&state).discovered_shares,
        Vec::new()
    );
    state.discovered_shares = vec![
        DiscoveredShare {
            peer_id: "peer-a".to_string(),
            offer: offer("a", "Alpha", 1),
        },
        DiscoveredShare {
            peer_id: "peer-b".to_string(),
            offer: offer("b", "Bravo", 2),
        },
    ];
    state.share_discovery_selection = 1;

    let rs = app_state_to_render_state(&state);
    assert_eq!(rs.discovered_shares.len(), 2);
    assert_eq!(rs.discovered_shares[0].peer_id, "peer-a");
    assert_eq!(rs.discovered_shares[1].offer.name, "Bravo");
    assert_eq!(rs.share_discovery_selection, 1);
}

#[test]
fn test_app_state_to_render_state_contact_nickname_editor() {
    let mut state = app_state();
    assert_eq!(
        app_state_to_render_state(&state).contact_nickname_target,
        None
    );

    state.begin_contact_nickname_edit(crate::tui::state::ContactNicknamePrompt {
        contact_user_id: "alice".to_string(),
        display_name: "Alice".to_string(),
    });
    state.chat_input.insert_str("Alice-Custom");

    let rs = app_state_to_render_state(&state);
    assert!(rs.is_editing_contact_nickname());
    assert_eq!(rs.contact_nickname_target.as_deref(), Some("Alice"));
    assert_eq!(rs.input_text, "Alice-Custom");
}
