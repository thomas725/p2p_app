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
#![allow(clippy::used_underscore_binding, clippy::significant_drop_tightening)]

use super::*;
use crate::tui::contact_actions::toggle_peer_block;
use crate::tui::early_out::{flip_mouse_capture_state, handle_close_dm_tab, toggle_mouse_capture};
use crate::tui::nickname_actions::{
    handle_nickname_key, prepare_nickname_update, update_dm_transcript_labels,
};
use crate::tui::settings_actions::{handle_settings_shortcut, remove_selected_network_peer};
use crate::tui::state::AppState;
use crate::tui::test_helpers::KeySession;
use crate::tui::test_helpers::app_state_with_peers;
use crate::tui::test_helpers::{
    app_state_with_chat_messages, app_state_with_dm_messages, test_app_state,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use p2p_app::tui_tabs::TabContent;
use serial_test::serial;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::{Mutex, mpsc};

fn wheel_event(kind: MouseEventKind) -> MouseEvent {
    MouseEvent {
        kind,
        column: 12,
        row: 7,
        modifiers: KeyModifiers::NONE,
    }
}

#[test]
#[serial]
fn test_dm_send_persistence_failure_is_visible_after_real_enter() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("dm-enter-failure.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut app = test_app_state();
    let tab = app.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    app.switch_to_tab(tab);
    app.chat_input.insert_str("hello");
    let state = Arc::new(Mutex::new(app));
    let moved_db_path = dir.path().join("dm-enter-failure.saved");
    std::fs::rename(&db_path, &moved_db_path).expect("move database out of the way");
    std::fs::create_dir(&db_path).expect("make the DB path unavailable");
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(8);
    let (render_tx, _) = mpsc::channel(1);
    let rt = tokio::runtime::Runtime::new().expect("runtime");

    rt.block_on(process_key_event(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    ));

    rt.block_on(async {
        let s = state.lock().await;
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Could not save outgoing DM locally")),
            "failure should be visible: {:?}",
            s.popup
        );
    });
    assert!(
        matches!(
            swarm_cmd_rx.try_recv(),
            Ok(p2p_app::SwarmCommand::SendDm { content, .. }) if content == "hello"
        ),
        "the warning must reflect that the command may already be queued"
    );
    p2p_app::db::reset_db_url();
}

fn left_click_event(row: u16, column: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

/// Drive a wheel scroll plus a tab-title click through the real mouse path.
/// A modal surface must reject both without changing state or queuing commands,
/// and the rendered frame must still show the owning surface.
async fn assert_mouse_is_inert<F>(state: AppState, marker: &str, click_column: u16, check: F)
where
    F: Fn(&AppState),
{
    let mut session = KeySession::new(state);
    assert!(
        !session
            .press_mouse(wheel_event(MouseEventKind::ScrollDown))
            .await
    );
    assert!(!session.press_mouse(left_click_event(0, click_column)).await);

    let frame = session.frame_text().await;
    assert!(
        frame.contains(marker),
        "missing {marker:?} in rendered frame"
    );
    {
        let s = session.state.lock().await;
        check(&s);
    }
    assert!(
        session.drain_commands().is_empty(),
        "an inert mouse event must not queue a swarm command"
    );
}

// ── update_dm_transcript_labels ──────────────────────────────────────────

#[test]
fn test_update_dm_transcript_labels_changes_nick() {
    let mut state = test_app_state();
    state.dm_messages.insert(
        "peer1".to_string(),
        std::collections::VecDeque::from(vec![
            "[OldNick] hello".to_string(),
            "[OldNick] how are you".to_string(),
            "[Other] hi".to_string(),
        ]),
    );
    update_dm_transcript_labels(&mut state, "peer1", "OldNick", "NewNick");
    let msgs = state.dm_messages.get("peer1").unwrap();
    assert_eq!(msgs[0], "[NewNick] hello");
    assert_eq!(msgs[1], "[NewNick] how are you");
    assert_eq!(msgs[2], "[Other] hi");
}

#[test]
fn test_update_dm_transcript_labels_no_match_does_nothing() {
    let mut state = test_app_state();
    state.dm_messages.insert(
        "peer1".to_string(),
        std::collections::VecDeque::from(vec!["[Other] hello".to_string()]),
    );
    update_dm_transcript_labels(&mut state, "peer1", "OldNick", "NewNick");
    assert_eq!(state.dm_messages.get("peer1").unwrap()[0], "[Other] hello");
}

#[test]
fn test_update_dm_transcript_labels_unknown_peer() {
    let mut state = test_app_state();
    update_dm_transcript_labels(&mut state, "unknown", "Old", "New");
    // no panic, no crash
}

// ── handle_close_dm_tab ──────────────────────────────────────────────────

#[test]
fn test_close_dm_tab_removes_tab() {
    let mut state = app_state_with_dm_messages("peer-close", 3);
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    handle_close_dm_tab(&mut state, &TabContent::Direct("peer-close".to_string()));
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before - 1);
}

#[test]
fn test_close_dm_tab_switches_to_previous_tab() {
    let mut state = app_state_with_dm_messages("peer-close", 3);
    state.active_tab = state.dynamic_tabs.total_tab_count() - 1;
    handle_close_dm_tab(&mut state, &TabContent::Direct("peer-close".to_string()));
    // Should fall back to previous tab
    assert!(state.active_tab < state.dynamic_tabs.total_tab_count());
}

#[test]
fn test_close_dm_tab_noop_on_chat_tab() {
    let mut state = test_app_state();
    handle_close_dm_tab(&mut state, &TabContent::Chat);
    assert_eq!(state.active_tab, 0);
}

// ── flip_mouse_capture_state ──────────────────────────────────────────

#[test]
fn test_flip_mouse_capture_toggles_on() {
    let mut state = test_app_state();
    state.env.mouse_capture = false;
    assert!(flip_mouse_capture_state(&mut state));
    assert!(state.env.mouse_capture);
}

#[test]
fn test_flip_mouse_capture_toggles_off() {
    let mut state = test_app_state();
    state.env.mouse_capture = true;
    assert!(!flip_mouse_capture_state(&mut state));
    assert!(!state.env.mouse_capture);
}

#[test]
fn test_flip_mouse_capture_returns_new_state() {
    let mut state = test_app_state();
    assert_eq!(
        flip_mouse_capture_state(&mut state),
        state.env.mouse_capture
    );
}

#[tokio::test]
async fn test_mouse_move_is_ignored_for_layout_but_tracks_hover_row() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let mouse_event = MouseEvent {
        kind: MouseEventKind::Moved,
        column: 12,
        row: 7,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };

    let exited = process_input_event(
        InputEvent::Mouse(mouse_event),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert!(render_rx.try_recv().is_err());
    assert_eq!(state.lock().await.last_mouse_row, 7);
}

#[tokio::test]
async fn test_mouse_drag_is_ignored_for_layout_but_tracks_hover_row() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let mouse_event = MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column: 12,
        row: 7,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };

    let exited = process_input_event(
        InputEvent::Mouse(mouse_event),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert!(render_rx.try_recv().is_err());
    assert_eq!(state.lock().await.last_mouse_row, 7);
}

#[tokio::test]
async fn test_mouse_click_noop_does_not_redraw() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let mouse_event = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 12,
        row: 40,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };

    let exited = process_input_event(
        InputEvent::Mouse(mouse_event),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert!(render_rx.try_recv().is_err());
}

#[tokio::test]
async fn test_mouse_scroll_noop_does_not_redraw() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let mouse_event = MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 12,
        row: 7,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };

    let exited = process_input_event(
        InputEvent::Mouse(mouse_event),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert!(render_rx.try_recv().is_err());
}

/// Send both wheel directions through the real dispatcher and assert the list
/// selection moves like the arrow keys, then returns, with a rendered frame on
/// the destination tab.
async fn assert_wheel_moves_list_selection<F>(
    state: AppState,
    frame_marker: &str,
    selected_marker: &str,
    selection: F,
) where
    F: Fn(&AppState) -> usize,
{
    let initial = selection(&state);
    let mut session = KeySession::new(state);

    assert!(
        !session
            .press_mouse(wheel_event(MouseEventKind::ScrollDown))
            .await
    );
    {
        let s = session.state.lock().await;
        assert_eq!(selection(&s), initial.saturating_add(1));
    }
    let frame = session.frame_text().await;
    assert!(
        frame.contains(frame_marker),
        "missing {frame_marker} in rendered frame"
    );
    assert!(
        frame.contains(selected_marker),
        "selected row {selected_marker} is not rendered"
    );

    assert!(
        !session
            .press_mouse(wheel_event(MouseEventKind::ScrollUp))
            .await
    );
    {
        let s = session.state.lock().await;
        assert_eq!(selection(&s), initial);
    }
}

#[tokio::test]
async fn test_mouse_wheel_moves_contacts_selection_through_real_dispatch() {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.peer_selection = 0;
    let selected_marker = state.contacts[1].display_name.clone();
    assert_wheel_moves_list_selection(state, "Contacts", &selected_marker, |s| s.peer_selection)
        .await;
}

#[tokio::test]
async fn test_mouse_wheel_moves_groups_selection_through_real_dispatch() {
    let mut state = groups_tab_state("g-wheel-1", "First");
    state
        .group_summaries
        .push(group_summary("g-wheel-2", "Second"));
    state.group_selection = 0;
    assert_wheel_moves_list_selection(state, "Groups", "Second", |s| s.group_selection).await;
}

#[tokio::test]
async fn test_mouse_wheel_moves_settings_selection_through_real_dispatch() {
    let mut state = test_app_state();
    state.active_tab = settings_tab_index(&state);
    state.network_peers = vec![
        p2p_app::network_config::NetworkPeer {
            id: 1,
            kind: "bootstrap".to_string(),
            multiaddr: "/ip4/127.0.0.1/tcp/4001".to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
        },
        p2p_app::network_config::NetworkPeer {
            id: 2,
            kind: "bootstrap".to_string(),
            multiaddr: "/ip4/127.0.0.2/tcp/4001".to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
        },
    ];
    state.network_peer_selection = 0;
    assert_wheel_moves_list_selection(state, "Info", "/ip4/127.0.0.2/tcp/4001", |s| {
        s.network_peer_selection
    })
    .await;
}

#[tokio::test]
async fn test_mouse_wheel_moves_shares_selection_through_real_dispatch() {
    let share = |id: &str| p2p_app::shares::Share {
        share_id: id.to_string(),
        owner_user_id: "user".to_string(),
        name: id.to_string(),
        kind: p2p_app::shares::ShareKind::Private,
        public_write: false,
        local_root: None,
        revision: 1,
        manifest: None,
    };
    let mut state = test_app_state();
    state.active_tab = shares_tab_index(&state);
    state.shares = vec![share("s-wheel-1"), share("s-wheel-2")];
    state.share_selection = 0;
    assert_wheel_moves_list_selection(state, "Shares", "s-wheel-2", |s| s.share_selection).await;
}

#[test]
#[serial]
fn test_share_selection_resets_grant_cursor_through_real_mouse_input() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let share = |id: &str| p2p_app::shares::Share {
            share_id: id.to_string(),
            owner_user_id: "user".to_string(),
            name: id.to_string(),
            kind: p2p_app::shares::ShareKind::Private,
            public_write: false,
            local_root: None,
            revision: 1,
            manifest: None,
        };
        let grant = |user_id: &str| p2p_app::shares::ShareGrant {
            user_id: user_id.to_string(),
            mode: p2p_app::shares::ShareMode::ReadOnly,
        };
        let mut state = test_app_state();
        state.active_tab = shares_tab_index(&state);
        state.terminal_width = 160;
        state.chat_area_height = 20;
        state.shares = vec![share("s-grant-1"), share("s-grant-2")];
        state
            .share_grants
            .insert("s-grant-1".to_string(), vec![grant("alice"), grant("bob")]);
        state
            .share_grants
            .insert("s-grant-2".to_string(), vec![grant("carol")]);
        state.share_selection = 0;
        state.share_grant_selection = 1;
        let mut session = KeySession::new(state);

        assert!(
            !session
                .press_mouse(wheel_event(MouseEventKind::ScrollDown))
                .await
        );
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_selection, 1);
            assert_eq!(
                s.share_grant_selection, 0,
                "wheel cannot carry a grant index"
            );
        }
        assert!(session.frame_text().await.contains("s-grant-2"));

        // A click back to the first share must also reset the cursor: the
        // pointer path shares the same selection method as the wheel.
        assert!(!session.press_mouse(left_click_event(2, 1)).await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_selection, 0);
            assert_eq!(s.share_grant_selection, 0);
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
}

#[tokio::test]
async fn test_mouse_wheel_on_peer_info_is_noop_without_redraw() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_peer_info_tab("peer-wheel".to_string());
    }
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_input_event(
        InputEvent::Mouse(wheel_event(MouseEventKind::ScrollDown)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert!(render_rx.try_recv().is_err(), "no-op wheel must not redraw");
    let s = state.lock().await;
    assert_eq!(s.peer_selection, 0);
    assert_eq!(s.chat_scroll_offset, 0);
}

// ── mouse ownership matches the modal/keyboard precedence ─────────────

/// A Contacts-backed state whose wheel would move the highlighted row and whose
/// row-0 click at column 1 would leave for the Chat tab without the mouse guard.
fn overlay_contacts_state() -> AppState {
    let mut s = app_state_with_peers(3);
    s.active_tab = 1;
    s.peer_selection = 0;
    s
}

#[tokio::test]
async fn test_device_binding_prompt_swallows_wheel_and_tab_click() {
    let mut s = overlay_contacts_state();
    s.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: "target-device".to_string(),
        device_pubkey: vec![0xAB, 0xCD],
    });
    assert_mouse_is_inert(s, "Link device to my account?", 1, |s| {
        let prompt = s
            .device_binding_prompt
            .as_ref()
            .expect("prompt still owns the screen");
        assert_eq!(prompt.device_id, "target-device");
        assert_eq!(prompt.device_pubkey, vec![0xAB, 0xCD]);
        assert_eq!(s.active_tab, 1);
        assert_eq!(s.peer_selection, 0);
    })
    .await;
}

#[tokio::test]
async fn test_friend_request_prompt_swallows_wheel_and_tab_click() {
    let mut s = overlay_contacts_state();
    let sender = libp2p::identity::Keypair::generate_ed25519();
    let sender_id = libp2p::PeerId::from_public_key(&sender.public()).to_string();
    s.local_peer_id = sender_id.clone();
    s.enqueue_friend_request(
        "tui-friend-mouse".to_string(),
        sender_id.clone(),
        None,
        "Friend request from a signed peer".to_string(),
    );
    assert_mouse_is_inert(s, "Friend request", 1, |s| {
        let prompt = s
            .friend_request_prompt
            .as_ref()
            .expect("prompt still owns the screen");
        assert_eq!(prompt.request_id, "tui-friend-mouse");
        assert_eq!(s.active_tab, 1);
        assert_eq!(s.peer_selection, 0);
    })
    .await;
}

#[tokio::test]
async fn test_group_leave_prompt_swallows_wheel_and_tab_click() {
    let mut s = groups_tab_state("g-mouse-1", "First");
    s.group_summaries.push(group_summary("g-mouse-2", "Second"));
    s.group_selection = 0;
    s.begin_group_leave("g-mouse-1".to_string(), "First".to_string());
    assert_mouse_is_inert(s, "Leave group", 1, |s| {
        let prompt = s
            .group_leave_prompt
            .as_ref()
            .expect("prompt still owns the screen");
        assert_eq!(prompt.group_id, "g-mouse-1");
        assert_eq!(s.active_tab, 2);
        assert_eq!(s.group_selection, 0);
        assert_eq!(s.group_summaries.len(), 2);
    })
    .await;
}

#[tokio::test]
async fn test_delete_prompt_swallows_wheel_and_tab_click() {
    let mut s = app_state_with_chat_messages(12);
    s.chat_area_height = 2;
    s.chat_scroll_offset = 0;
    s.begin_delete_message(5, false, "delete me".to_string(), TabContent::Chat);
    assert_mouse_is_inert(s, "Delete message?", 12, |s| {
        let prompt = s
            .delete_message_prompt
            .as_ref()
            .expect("prompt still owns the screen");
        assert_eq!(prompt.message_id, 5);
        assert_eq!(s.active_tab, 0);
        assert_eq!(s.chat_scroll_offset, 0);
        assert!(s.auto_scroll.chat);
    })
    .await;
}

#[tokio::test]
async fn test_call_overlay_swallows_wheel_and_tab_click() {
    let mut s = overlay_contacts_state();
    s.call_session = Some(p2p_app::CallSession {
        call_id: "call-mouse".to_string(),
        device_id: "bob-d1".to_string(),
        state: p2p_app::CallState::InCall,
    });
    assert_mouse_is_inert(s, "In call with", 1, |s| {
        let call = s.call_session.as_ref().expect("call still owns the screen");
        assert_eq!(call.call_id, "call-mouse");
        assert_eq!(call.state, p2p_app::CallState::InCall);
        assert_eq!(s.active_tab, 1);
        assert_eq!(s.peer_selection, 0);
    })
    .await;
}

#[tokio::test]
async fn test_modal_editor_swallows_wheel_and_tab_click() {
    let mut s = overlay_contacts_state();
    s.own_nickname.clear();
    s.begin_self_nickname_edit();
    s.chat_input.insert_str("draft");
    assert_mouse_is_inert(s, "Edit Nickname", 1, |s| {
        assert!(s.is_editing_nickname());
        assert_eq!(s.chat_input.lines().join(""), "draft");
        assert_eq!(s.active_tab, 1);
        assert_eq!(s.peer_selection, 0);
    })
    .await;
}

/// A visible validation popup is dismissed by a click even while an editor
/// owns the keyboard; with no popup left, the editor keeps ownership of the
/// pointer. The wheel never dismisses the popup and never edits the table.
#[tokio::test]
async fn test_click_dismisses_popup_before_modal_editor_keeps_pointer() {
    let mut state = overlay_contacts_state();
    state.begin_dial_peer();
    state.chat_input.insert_str("/ip4/1.2.3.4/tcp/4001");
    state.popup = Some("validation hint for click test".to_string());
    let mut session = KeySession::new(state);

    assert!(
        session
            .frame_text()
            .await
            .contains("validation hint for click test")
    );
    assert!(
        !session
            .press_mouse(wheel_event(MouseEventKind::ScrollDown))
            .await
    );
    assert!(!session.press_mouse(left_click_event(0, 1)).await);

    let frame = session.frame_text().await;
    assert!(
        frame.contains("Dial peer address"),
        "editor hint missing: {frame}"
    );
    assert!(!frame.contains("validation hint for click test"));
    {
        let s = session.state.lock().await;
        assert_eq!(s.popup, None);
        assert!(s.is_dialing_peer());
        assert_eq!(s.chat_input.lines().join(""), "/ip4/1.2.3.4/tcp/4001");
        assert_eq!(s.active_tab, 1);
        assert_eq!(s.peer_selection, 0);
    }
    assert_eq!(session.drain_commands().len(), 0);
}

/// Contacts search is an inline filter, not a modal editor: the wheel still
/// navigates the roster and a tab click still commits the query through the
/// normal focus-finalization path.
#[tokio::test]
async fn test_contacts_search_keeps_click_to_finalize_and_wheel_selection() {
    let mut state = overlay_contacts_state();
    state.begin_contact_search();
    state.set_contact_search("peer");
    let mut session = KeySession::new(state);

    assert!(session.frame_text().await.contains("Search Contacts"));
    assert!(
        !session
            .press_mouse(wheel_event(MouseEventKind::ScrollDown))
            .await
    );
    {
        let s = session.state.lock().await;
        assert_eq!(s.peer_selection, 1);
        assert!(s.is_searching_contacts());
        assert_eq!(s.contact_search, "peer");
    }

    // Column 1 is the Chat tab title; the click must switch focus and finalize
    // the inline search while keeping its applied filter.
    assert!(!session.press_mouse(left_click_event(0, 1)).await);
    let frame = session.frame_text().await;
    assert!(frame.contains("Chat"), "Chat tab missing: {frame}");
    {
        let s = session.state.lock().await;
        assert_eq!(s.active_tab, 0);
        assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
        assert_eq!(s.contact_search, "peer");
        assert_eq!(s.chat_input.lines().join(""), "");
    }
    assert_eq!(session.drain_commands().len(), 0);
}

// ── process_key_event ─────────────────────────────────────────────────

#[tokio::test]
async fn test_esc_returns_to_chat_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    {
        let mut s = state.lock().await;
        s.active_tab = 2;
    }

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.active_tab, 0);
    assert!(render_rx.try_recv().is_ok());
}

#[tokio::test]
async fn test_ctrl_q_returns_exit_signal() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(exited);
}

#[tokio::test]
async fn test_ctrl_d_looks_up_a_peer_id_on_the_info_tab() {
    let mut initial = test_app_state();
    // Info is found by content, never by a hard-coded suffix index.
    initial.active_tab = (0..initial.dynamic_tabs.total_tab_count())
        .find(|i| {
            matches!(
                initial.dynamic_tabs.tab_index_to_content(*i),
                TabContent::Settings
            )
        })
        .expect("Info tab exists");
    let mut session = KeySession::new(initial);

    session
        .press_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL))
        .await;
    {
        let s = session.state.lock().await;
        assert!(s.is_looking_up_peer());
    }
    session.type_text("12D3KooWpeer").await;
    session.press_code(KeyCode::Enter).await;

    match session.drain_commands().first() {
        Some(p2p_app::SwarmCommand::LookupPeer { peer_id }) => {
            assert_eq!(peer_id, "12D3KooWpeer");
        }
        other => panic!("expected lookup command, got {other:?}"),
    }
    let s = session.state.lock().await;
    assert_eq!(s.pending_peer_lookup.as_deref(), Some("12D3KooWpeer"));
}

#[tokio::test]
async fn test_ctrl_d_while_lookup_is_pending_does_not_start_a_second_one() {
    let mut initial = test_app_state();
    initial.active_tab = (0..initial.dynamic_tabs.total_tab_count())
        .find(|i| {
            matches!(
                initial.dynamic_tabs.tab_index_to_content(*i),
                TabContent::Settings
            )
        })
        .expect("Info tab exists");
    let mut session = KeySession::new(initial);

    session.press_ctrl_char('d').await;
    session.type_text("12D3KooWfirst").await;
    session.press_code(KeyCode::Enter).await;
    assert_eq!(session.drain_commands().len(), 1);

    // While the query runs the prompt is closed, so a second Ctrl+D reaches
    // the chord handler. It must be consumed without arming another lookup.
    session.press_ctrl_char('d').await;
    let s = session.state.lock().await;
    assert!(!s.is_looking_up_peer());
    assert_eq!(s.pending_peer_lookup.as_deref(), Some("12D3KooWfirst"));
    drop(s);
    assert!(session.drain_commands().is_empty());
}

#[tokio::test]
async fn test_esc_dismisses_popup() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    {
        let mut s = state.lock().await;
        s.popup = Some("notice".to_string());
    }

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.popup, None);
    assert!(render_rx.try_recv().is_ok());
}

#[tokio::test]
async fn test_char_input_adds_to_chat() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert!(s.chat_input.lines().join("").contains('h'));
    assert!(render_rx.try_recv().is_ok());
}

#[tokio::test]
async fn test_enter_without_text_does_not_send() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    // No SwarmCommand should be sent for empty message
    assert!(render_rx.try_recv().is_ok());
}

// ── toggle_mouse_capture ──────────────────────────────────────────────

#[test]
fn test_toggle_mouse_capture_toggles_state() {
    let mut state = test_app_state();
    state.env.mouse_capture = false;
    toggle_mouse_capture(&mut state);
    assert!(state.env.mouse_capture);
    toggle_mouse_capture(&mut state);
    assert!(!state.env.mouse_capture);
}

// ── parse_file_command ────────────────────────────────────────────────

#[test]
fn test_parse_file_command_extracts_path() {
    assert_eq!(
        parse_file_command("/file /tmp/notes.txt"),
        Some("/tmp/notes.txt".to_string())
    );
    assert_eq!(
        parse_file_command("  /file  some dir/a b.txt  "),
        Some("some dir/a b.txt".to_string())
    );
}

#[test]
fn test_parse_file_command_rejects_non_commands() {
    assert_eq!(parse_file_command("/file"), None);
    assert_eq!(parse_file_command("/file "), None);
    assert_eq!(parse_file_command("send /file to the group"), None);
    assert_eq!(parse_file_command("hello"), None);
    assert_eq!(parse_file_command(""), None);
}

// ── handle_enter_key ──────────────────────────────────────────────────

#[test]
fn test_enter_key_in_peers_tab_opens_dm() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = app_state_with_peers(3);
        state.active_tab = 1; // Contacts tab
        let dm_count_before = state.dynamic_tabs.dm_tab_count();
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        handle_enter_key(
            &mut state,
            &swarm_cmd_tx,
            false,
            p2p_app::tui_tabs::TabContent::Contacts,
        )
        .await;

        assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before + 1);
        assert!(state.active_tab >= dm_count_before);
    });
    p2p_app::db::reset_db_url();
}

// ── Peer blocklist toggle (US-054) ───────────────────────────────────────

#[test]
fn test_blocklist_toggle_from_peer_info_tab() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let peer_id = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id()
        .to_string();
    let mut state = app_state_with_peers(0);
    let tab_idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
    state.active_tab = tab_idx;
    let tab = p2p_app::tui_tabs::TabContent::PeerInfo(peer_id.clone());
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

    // First press mutes the peer: it is persisted, the UI set is refreshed, and
    // the live connection is closed (the boundary only refuses new ones).
    toggle_peer_block(&tab, &mut state, &swarm_cmd_tx);
    assert!(matches!(
        swarm_cmd_rx.try_recv(),
        Ok(SwarmCommand::DisconnectPeer { .. })
    ));
    assert!(state.blocked_peers.contains(&peer_id));
    assert!(p2p_app::blocklist::is_blocked(&peer_id));
    assert_eq!(
        state.popup.as_deref(),
        Some("Peer blocked: its traffic is now dropped.")
    );

    // Second press unmutes it again (and queues no disconnect).
    toggle_peer_block(&tab, &mut state, &swarm_cmd_tx);
    assert!(swarm_cmd_rx.try_recv().is_err());
    assert!(!state.blocked_peers.contains(&peer_id));
    assert!(!p2p_app::blocklist::is_blocked(&peer_id));
    assert_eq!(state.popup.as_deref(), Some("Peer unblocked."));

    p2p_app::db::reset_db_url();
}

#[test]
fn test_blocklist_toggle_reports_disconnect_queue_failure() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let peer_id = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id()
        .to_string();
    let mut state = app_state_with_peers(0);
    let tab_idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
    state.active_tab = tab_idx;
    let tab = p2p_app::tui_tabs::TabContent::PeerInfo(peer_id.clone());
    let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
    drop(swarm_cmd_rx);

    toggle_peer_block(&tab, &mut state, &swarm_cmd_tx);

    assert!(state.blocked_peers.contains(&peer_id));
    assert!(p2p_app::blocklist::is_blocked(&peer_id));
    let popup = state.popup.as_deref().unwrap_or_default();
    assert_eq!(
        popup,
        "Peer blocked, but disconnect could not be queued (node not running)"
    );

    p2p_app::db::reset_db_url();
}

// ── shortcut help overlay ────────────────────────────────────────────────

#[tokio::test]
async fn test_question_mark_opens_shortcut_help_without_typing() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(
        s.popup.as_deref(),
        Some(p2p_app::tui_render::shortcuts_help_text())
    );
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_any_key_dismisses_shortcut_help() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let open = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);
    let _ = process_key_event(open, &state, &swarm_cmd_tx, &render_tx).await;
    while render_rx.try_recv().is_ok() {}

    let dismiss = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty());
    let _ = process_key_event(dismiss, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.popup.is_none());
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_question_mark_is_literal_while_editing_a_nickname() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.input_mode = p2p_app::InputMode::EditingNickname;
        s.chat_input.insert_str("nick");
    }
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.popup.is_none());
    assert_eq!(s.chat_input.lines().join(""), "nick?");
}

#[tokio::test]
async fn test_ctrl_question_mark_does_not_open_shortcut_help() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.popup.is_none());
    assert_eq!(s.chat_input.lines().join(""), "");
}

// ── Contacts search key flow ─────────────────────────────────────────────

/// Press one key and drain the render channel.
///
/// `process_key_event` renders once per handled key; with a live receiver on a
/// single-slot channel the second send would block forever, so the tests drain
/// after every press.
async fn press_contacts_key(
    key: KeyEvent,
    state: &Arc<Mutex<AppState>>,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
    render_rx: &mut mpsc::Receiver<RenderEvent>,
) {
    let _ = process_key_event(key, state, swarm_cmd_tx, render_tx).await;
    while render_rx.try_recv().is_ok() {}
}

#[tokio::test]
async fn test_slash_key_on_contacts_starts_a_search_and_filters() {
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 1; // Contacts tab
        // Give the table rows the search can match (the helper's peers carry
        // generated names, so filter on a device peer id substring).
        s.contacts_all = s.contacts.clone();
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    // A key press renders once, so the channel is drained between presses (a
    // full single-slot channel with a live receiver would block the send).
    let (render_tx, mut render_rx) = mpsc::channel(1);

    // `/` opens the search box (and consumes the key: it must not sort).
    press_contacts_key(
        KeyEvent::new(KeyCode::Char('/'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
        &mut render_rx,
    )
    .await;
    let all_rows = {
        let s = state.lock().await;
        assert!(s.is_searching_contacts());
        assert_eq!(s.input_mode, p2p_app::InputMode::SearchingContacts);
        s.contacts.len()
    };
    assert!(all_rows > 0);

    // Typing narrows the table; the query mirrors the shared input box.
    let mut query = String::new();
    for c in "zzz-no-such-contact".chars() {
        query.push(c);
        press_contacts_key(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
            &mut render_rx,
        )
        .await;
    }
    {
        let s = state.lock().await;
        assert_eq!(s.contact_search, query);
        assert_eq!(s.contacts.len(), 0);
    }

    // Backspace widens it again (last char removed).
    press_contacts_key(
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
        &mut render_rx,
    )
    .await;
    {
        let s = state.lock().await;
        assert_eq!(s.contact_search.len(), query.len() - 1);
    }

    // Esc exits the search and clears the filter.
    press_contacts_key(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
        &mut render_rx,
    )
    .await;
    {
        let s = state.lock().await;
        assert!(!s.is_searching_contacts());
        assert_eq!(s.contact_search, "");
        assert_eq!(s.contacts.len(), all_rows);
    }
}

#[tokio::test]
async fn test_contacts_search_filters_by_peer_id_fragment() {
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 1; // Contacts tab
        s.contacts_all = vec![
            p2p_app::contacts::ContactRow {
                contact_id: "user-a".to_string(),
                is_user: true,
                display_name: "Alice".to_string(),
                device_count: 1,
                device_rows: vec![p2p_app::contacts::ContactDevice {
                    peer_id: "peer-abc-123".to_string(),
                    display_name: "Alice Phone".to_string(),
                    first_seen: "2024-01-01 00:00:00".to_string(),
                    last_seen: "2024-01-01 00:00:00".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                }],
                first_seen: "2024-01-01 00:00:00".to_string(),
                last_seen: "2024-01-01 00:00:00".to_string(),
                dm_count: 0,
                broadcast_sent_to_peer: 0,
            },
            p2p_app::contacts::ContactRow {
                contact_id: "user-b".to_string(),
                is_user: true,
                display_name: "Bob".to_string(),
                device_count: 1,
                device_rows: vec![p2p_app::contacts::ContactDevice {
                    peer_id: "peer-xyz-999".to_string(),
                    display_name: "Bob Laptop".to_string(),
                    first_seen: "2024-01-01 00:00:00".to_string(),
                    last_seen: "2024-01-01 00:00:00".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                }],
                first_seen: "2024-01-01 00:00:00".to_string(),
                last_seen: "2024-01-01 00:00:00".to_string(),
                dm_count: 0,
                broadcast_sent_to_peer: 0,
            },
        ];
        s.contacts = s.contacts_all.clone();
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    press_contacts_key(
        KeyEvent::new(KeyCode::Char('/'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
        &mut render_rx,
    )
    .await;
    for c in "ABC-123".chars() {
        press_contacts_key(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
            &mut render_rx,
        )
        .await;
    }
    let s = state.lock().await;
    assert_eq!(s.contacts.len(), 1);
    assert_eq!(s.contacts[0].contact_id, "user-a");
}

#[tokio::test]
async fn test_enter_key_keeps_the_contacts_search_filter() {
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 1;
        s.contacts_all = s.contacts.clone();
        s.begin_contact_search();
        s.chat_input.insert_str("peer");
        s.set_contact_search("peer");
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
    let _ = process_key_event(enter, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(!s.is_searching_contacts());
    assert_eq!(s.contact_search, "peer");
    // Enter must not have opened a DM tab from the filtered selection.
    assert_eq!(s.dynamic_tabs.dm_tab_count(), 0);
}

/// Drive a real Tab/BackTab press from an active Contacts search. The query
/// stays as the applied filter, the shared editor is empty on the destination
/// tab, and the rendered input title no longer claims the search box is open.
async fn assert_contact_search_finalized_on_tab_key(key: KeyCode, expected_tab: usize) {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.contacts_all = state.contacts.clone();
    let mut session = KeySession::new(state);

    assert!(!session.press_char('/').await);
    assert!(!session.type_text("peer1").await);
    {
        let s = session.state.lock().await;
        assert!(s.is_searching_contacts());
        assert_eq!(s.contact_search, "peer1");
        assert_eq!(s.chat_input.lines().join("\n"), "peer1");
        assert_eq!(s.contacts.len(), 1);
    }
    assert!(
        session.frame_text().await.contains("Search Contacts"),
        "search box should be visible before switching tabs"
    );

    assert!(!session.press_code(key).await);
    {
        let s = session.state.lock().await;
        assert_eq!(s.active_tab, expected_tab);
        assert!(!s.is_searching_contacts());
        assert_eq!(s.contact_search, "peer1", "the applied filter survives");
        assert_eq!(s.chat_input.lines().join("\n"), "");
        assert_eq!(s.contacts.len(), 1);
    }
    assert!(
        !session.frame_text().await.contains("Search Contacts"),
        "search box followed the user to the destination tab"
    );
}

#[tokio::test]
async fn test_tab_out_of_contacts_search_finalizes_the_query() {
    assert_contact_search_finalized_on_tab_key(KeyCode::Tab, 2).await;
}

#[tokio::test]
async fn test_back_tab_out_of_contacts_search_finalizes_the_query() {
    assert_contact_search_finalized_on_tab_key(KeyCode::BackTab, 0).await;
}

#[tokio::test]
async fn test_esc_clears_contacts_search_and_restores_contacts() {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.contacts_all = state.contacts.clone();
    let mut session = KeySession::new(state);

    assert!(!session.press_char('/').await);
    assert!(!session.type_text("peer1").await);
    {
        let s = session.state.lock().await;
        assert!(s.is_searching_contacts());
        assert_eq!(s.contact_search, "peer1");
        assert_eq!(s.contacts.len(), 1);
    }

    assert!(!session.press_code(KeyCode::Esc).await);
    {
        let s = session.state.lock().await;
        assert!(!s.is_searching_contacts());
        assert_eq!(s.contact_search, "");
        assert_eq!(s.chat_input.lines().join("\n"), "");
        assert_eq!(
            s.contacts.len(),
            3,
            "Esc should clear the filter and restore contacts"
        );
    }
    assert!(
        !session.frame_text().await.contains("Search Contacts"),
        "search box should close after Esc"
    );
}

#[tokio::test]
async fn test_ctrl_w_closes_peer_info_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_peer_info_tab("peer-info-1".to_string());
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
    assert!(s.active_tab < s.dynamic_tabs.total_tab_count());
}

#[tokio::test]
async fn test_ctrl_w_closes_dm_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_dm_tab("peer-dm-1".to_string());
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.dm_tab_count(), 0);
    assert!(s.active_tab < s.dynamic_tabs.total_tab_count());
}

#[tokio::test]
async fn test_ctrl_w_closes_group_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s
            .dynamic_tabs
            .add_group_tab("grp-1".to_string(), "Group 1".to_string());
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.group_tab_count(), 0);
    assert!(s.active_tab < s.dynamic_tabs.total_tab_count());
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_fixed_chat_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = 0; // Chat
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, 0);
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_settings_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = settings_tab_index(&s); // Settings
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, settings_tab_index(&s));
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_log_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let log_tab = {
        let mut s = state.lock().await;
        let idx = (0..s.dynamic_tabs.total_tab_count())
            .find(|&i| matches!(s.dynamic_tabs.tab_index_to_content(i), TabContent::Log))
            .expect("log tab");
        s.active_tab = idx;
        idx
    };
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, log_tab);
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_contacts_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let contacts_tab = {
        let mut s = state.lock().await;
        let idx = (0..s.dynamic_tabs.total_tab_count())
            .find(|&i| matches!(s.dynamic_tabs.tab_index_to_content(i), TabContent::Contacts))
            .expect("contacts tab");
        s.active_tab = idx;
        idx
    };
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, contacts_tab);
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_groups_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let groups_tab = {
        let mut s = state.lock().await;
        let idx = (0..s.dynamic_tabs.total_tab_count())
            .find(|&i| matches!(s.dynamic_tabs.tab_index_to_content(i), TabContent::Groups))
            .expect("groups tab");
        s.active_tab = idx;
        idx
    };
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, groups_tab);
}

#[tokio::test]
async fn test_ctrl_w_does_not_close_shares_tab() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let shares_tab = {
        let mut s = state.lock().await;
        let idx = (0..s.dynamic_tabs.total_tab_count())
            .find(|&i| matches!(s.dynamic_tabs.tab_index_to_content(i), TabContent::Shares))
            .expect("shares tab");
        s.active_tab = idx;
        idx
    };
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let before = state.lock().await.dynamic_tabs.total_tab_count();

    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.total_tab_count(), before);
    assert_eq!(s.active_tab, shares_tab);
}

#[tokio::test]
async fn test_i_key_in_peers_tab_opens_peer_info() {
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    state.lock().await.active_tab = 1; // Contacts tab
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(matches!(content, TabContent::PeerInfo(_)));
}

#[tokio::test]
async fn test_ctrl_i_key_in_direct_tab_opens_peer_info() {
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 3; // Direct tab for "peer-dm"
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(matches!(content, TabContent::PeerInfo(_)));
}

#[tokio::test]
async fn test_ctrl_tab_is_noop_on_direct_tab() {
    // On a kitty-enabled terminal Ctrl+I arrives as `Char('i')`+CONTROL, never
    // as `Tab`+CONTROL, so `Tab`+CONTROL on a Direct tab (like anywhere else)
    // must be a no-op: no Peer Info, no tab switch.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 3; // Direct tab for "peer-dm"
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 3);
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_bare_tab_in_direct_tab_navigates_on_kitty_and_nonkitty() {
    // A bare Tab byte must always cycle tabs on a Direct tab — whether the
    // terminal delivers kitty encoding (WezTerm) or collapses Ctrl+I to 0x09
    // (Konsole). Peer Info on a Direct tab is opened by Ctrl+I (kitty) or
    // Ctrl+? (non-kitty), never by sacrificing the Tab key.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 3; // Direct tab for "peer-dm"
        s.env.kitty_keyboard_active = false; // collapsed (non-kitty) terminal
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 4); // Log tab (after Chat, Peers, Groups, DM)
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_bare_tab_in_direct_tab_navigates_when_kitty_active() {
    // On a terminal that genuinely delivers kitty encoding (e.g. WezTerm with
    // `enable_kitty_keyboard`), a bare Tab byte is a REAL Tab and must cycle
    // tabs — not open Peer Info. This is the default (`kitty_keyboard_active =
    // true`) state.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 3; // Direct tab for "peer-dm"
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 4); // Log tab (after Chat, Peers, Groups, DM)
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_p_in_direct_tab_opens_peer_info_nonkitty() {
    // On a non-kitty terminal Ctrl+P sends the control byte 0x10 (DLE), which
    // crossterm decodes as `Char('p')`+CONTROL. On a Direct tab it must open
    // the partner's Peer Info (Konsole cannot distinguish Ctrl+? from a plain
    // '?', so Ctrl+P is the non-kitty binding).
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 3; // Direct tab for "peer-dm"
        s.env.kitty_keyboard_active = false; // non-kitty terminal
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(matches!(content, TabContent::PeerInfo(_)));
}

#[tokio::test]
async fn test_ctrl_p_in_direct_tab_opens_peer_info_kitty() {
    // Ctrl+P is a universal binding: it must also work on kitty terminals
    // (where Ctrl+I additionally opens Peer Info as `Char('i')`+CONTROL).
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 3; // Direct tab for "peer-dm"
        s.env.kitty_keyboard_active = true; // kitty terminal (default)
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(matches!(content, TabContent::PeerInfo(_)));
}

#[tokio::test]
async fn test_ctrl_p_in_chat_opens_newest_sender_peer_info() {
    // Chat has no single partner: Ctrl+P targets the newest row with a known
    // sender, and must never type a literal 'p' into the composer.
    let state = Arc::new(Mutex::new(app_state_with_chat_messages(3)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "peer2"),
        "unexpected tab: {content:?}"
    );
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_p_in_group_chat_opens_newest_known_sender() {
    let mut initial = app_state_with_dm_messages("peer-dm", 3);
    let group_tab = initial
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    initial.active_tab = group_tab;
    initial.group_messages.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([
            "own".to_string(),
            "from A".to_string(),
            "from B".to_string(),
        ]),
    );
    initial.group_message_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([None, Some("m-1".to_string()), Some("m-2".to_string())]),
    );
    initial.group_message_db_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([None, None, None]),
    );
    initial.group_message_device_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([
            None,
            Some("sender-a".to_string()),
            Some("sender-b".to_string()),
        ]),
    );
    let state = Arc::new(Mutex::new(initial));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "sender-b"),
        "unexpected tab: {content:?}"
    );
}

#[tokio::test]
async fn test_ctrl_p_is_noop_on_log_tab() {
    // Log lines have no sender, so Ctrl+P is consumed as a no-op and never
    // typed as literal 'p'.
    let initial = app_state_with_dm_messages("peer-dm", 3);
    let log_tab = (0..initial.dynamic_tabs.total_tab_count())
        .find(|&i| {
            matches!(
                initial.dynamic_tabs.tab_index_to_content(i),
                TabContent::Log
            )
        })
        .expect("test state has a Log tab");
    let state = Arc::new(Mutex::new(initial));
    state.lock().await.active_tab = log_tab;
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, log_tab);
    assert_eq!(s.chat_input.lines().join(""), "");
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_p_on_settings_prefers_first_connected_peer() {
    // Settings has two peer-bearing sections. Ctrl+P targets the first
    // connected peer by ID, not the first bound device or a HashSet order.
    let initial = {
        let _guard = p2p_app_test_support::test_db_lock()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("settings-ctrl-p.db");
        p2p_app::db::set_db_url(db_path.to_str().unwrap());
        p2p_app::db::init_database().unwrap();

        let mut s = test_app_state();
        s.active_tab = settings_tab_index(&s);
        s.connected.on_peer_connected("peer-z".to_string());
        s.connected.on_peer_connected("peer-a".to_string());
        s.own_user_devices = vec![
            ("device-z".to_string(), "later".to_string()),
            ("device-a".to_string(), "earlier".to_string()),
        ];
        s
    };
    let state = Arc::new(Mutex::new(initial));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "peer-a"),
        "unexpected tab: {content:?}"
    );
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 1);
    assert_eq!(s.chat_input.lines().join(""), "");
    drop(s);
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_ctrl_p_on_settings_falls_back_to_bound_device() {
    let initial = {
        let _guard = p2p_app_test_support::test_db_lock()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("settings-ctrl-p.db");
        p2p_app::db::set_db_url(db_path.to_str().unwrap());
        p2p_app::db::init_database().unwrap();

        let mut s = test_app_state();
        s.active_tab = settings_tab_index(&s);
        s.own_user_devices = vec![
            ("device-z".to_string(), "later".to_string()),
            ("device-a".to_string(), "earlier".to_string()),
        ];
        s
    };
    let state = Arc::new(Mutex::new(initial));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "device-a"),
        "unexpected tab: {content:?}"
    );
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 1);
    drop(s);
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_ctrl_p_on_settings_without_targets_is_noop() {
    let initial = {
        let _guard = p2p_app_test_support::test_db_lock()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("settings-ctrl-p.db");
        p2p_app::db::set_db_url(db_path.to_str().unwrap());
        p2p_app::db::init_database().unwrap();

        let mut s = test_app_state();
        s.active_tab = settings_tab_index(&s);
        s
    };
    let state = Arc::new(Mutex::new(initial));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Settings
    ));
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
    assert_eq!(s.chat_input.lines().join(""), "");
    drop(s);
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_bare_tab_on_chat_tab_still_navigates() {
    // The bare Tab byte keeps cycling tabs on non-Direct tabs.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 0; // Chat tab
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 1); // Contacts tab
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_i_key_in_direct_tab_types_into_input() {
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 3; // Direct tab for "peer-dm"
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.chat_input.lines().join("").contains('i'));
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_tab_is_noop_on_peers_tab() {
    // `Tab`+CONTROL is the CSI-u encoding of Ctrl+I on some terminals; on a
    // non-Direct tab it must neither open Peer Info nor cycle tabs.
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    state.lock().await.active_tab = 1; // Contacts tab
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 1);
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_i_is_noop_on_non_direct_tabs() {
    // On terminals honoring DISAMBIGUATE_ESCAPE_CODES, Ctrl+I arrives as
    // `Char('i')`+CONTROL, distinguishable from a real Tab. On such terminals
    // it must do nothing: no Peer Info, no tab switch, no 'i' typed.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 0; // Chat tab (input enabled)
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 0);
    assert_eq!(s.chat_input.lines().join(""), "");
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_tab_is_noop_on_chat_tab() {
    // `Tab`+CONTROL is the CSI-u encoding of Ctrl+I on some terminals; on an
    // input-enabled non-Direct tab it must not type, navigate, or open info.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 0; // Chat tab (input enabled)
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 0);
    assert_eq!(s.chat_input.lines().join(""), "");
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_backtab_in_direct_tab_still_navigates_backward() {
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    state.lock().await.active_tab = 3; // Direct tab for "peer-dm"
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::BackTab, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 2); // Groups tab (DM tabs sit after the fixed tabs)
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_legacy_bare_tab_on_chat_tab_still_navigates() {
    // Without protocol support Ctrl+I on a non-Direct tab is byte-identical to
    // Tab, so it keeps cycling tabs there.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.env.kitty_keyboard_active = false;
        s.active_tab = 0; // Chat tab
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 1); // Contacts tab
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_legacy_plain_i_on_direct_tab_still_types() {
    // Even without protocol support, a bare `i` (no CONTROL) must keep typing
    // into the DM input box instead of being mistaken for Ctrl+I.
    let state = Arc::new(Mutex::new(app_state_with_dm_messages("peer-dm", 3)));
    {
        let mut s = state.lock().await;
        s.env.kitty_keyboard_active = false;
        s.active_tab = 3; // Direct tab for "peer-dm"
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.chat_input.lines().join("").contains('i'));
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_ctrl_tab_on_peers_tab_is_noop() {
    // `Tab`+CONTROL is the CSI-u spelling of Ctrl+I. On a non-Direct tab it is
    // a no-op: it neither opens Peer Info nor cycles tabs.
    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    {
        let mut s = state.lock().await;
        s.active_tab = 1; // Contacts tab
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.active_tab, 1); // still Contacts tab
    assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
}

#[tokio::test]
async fn test_enter_key_in_peer_info_tab_opens_dm() {
    {
        let _guard = p2p_app_test_support::test_db_lock()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _dir = TempDir::new().unwrap();
        let db_path = _dir.path().join("test.db");
        p2p_app::db::set_db_url(db_path.to_str().unwrap());
        p2p_app::db::init_database().unwrap();
    }

    let state = Arc::new(Mutex::new(app_state_with_peers(3)));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_peer_info_tab("peer-1".to_string());
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert_eq!(s.dynamic_tabs.dm_tab_count(), 1);
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_enter_key_in_peers_tab_empty_list_is_noop() {
    let mut state = test_app_state();
    state.active_tab = 1; // Contacts tab
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    handle_enter_key(
        &mut state,
        &swarm_cmd_tx,
        false,
        p2p_app::tui_tabs::TabContent::Contacts,
    )
    .await;

    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before);
}

#[tokio::test]
async fn test_shift_enter_inserts_newline() {
    let mut state = test_app_state();
    state.chat_input.insert_str("hello");
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    handle_enter_key(
        &mut state,
        &swarm_cmd_tx,
        true,
        p2p_app::tui_tabs::TabContent::Chat,
    )
    .await;

    let text = state.chat_input.lines().join("\n");
    assert_eq!(text, "hello\n");
}

#[tokio::test]
async fn test_shift_enter_in_peers_tab_is_noop() {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    handle_enter_key(
        &mut state,
        &swarm_cmd_tx,
        true,
        p2p_app::tui_tabs::TabContent::Contacts,
    )
    .await;

    // Shift+Enter in Contacts tab (input disabled) is a noop
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before);
}

// ── handle_nickname_submission ────────────────────────────────────────

#[tokio::test]
async fn test_nickname_submission_empty_clears_edit() {
    let mut state = test_app_state();
    state.input_mode = p2p_app::InputMode::EditingNickname;
    state.editing_nickname_peer = Some("p1".to_string());
    // chat_input is empty -> prepare_nickname_update returns None
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    handle_nickname_submission(&mut state, &swarm_cmd_tx).await;

    assert!(!state.is_editing_nickname());
    assert_eq!(state.editing_nickname_peer, None);
}

#[test]
fn test_nickname_submission_per_peer_sends_dm() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.input_mode = p2p_app::InputMode::EditingNickname;
        state.editing_nickname_peer = Some("peer-nick".to_string());
        state.own_nickname = "OldGlobal".to_string();
        state.chat_input.insert_str("NewPerPeer");
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

        handle_nickname_submission(&mut state, &swarm_cmd_tx).await;

        assert!(!state.is_editing_nickname());
        assert_eq!(
            state.self_nicknames_for_peers.get("peer-nick"),
            Some(&"NewPerPeer".to_string())
        );
        // Should have sent a SendDm with the new nickname
        let cmd = tokio::time::timeout(std::time::Duration::from_millis(100), swarm_cmd_rx.recv())
            .await
            .expect("timeout")
            .expect("expected SendDm");
        match cmd {
            SwarmCommand::SendDm {
                peer_id, nickname, ..
            } => {
                assert_eq!(peer_id, "peer-nick");
                assert_eq!(nickname, Some("NewPerPeer".to_string()));
            }
            _ => panic!("expected SendDm"),
        }
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_nickname_submission_global_updates_own_nickname() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.input_mode = p2p_app::InputMode::EditingNickname;
        state.editing_nickname_peer = None;
        state.own_nickname = "OldGlobal".to_string();
        state.chat_input.insert_str("NewGlobal");
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        handle_nickname_submission(&mut state, &swarm_cmd_tx).await;

        assert!(!state.is_editing_nickname());
        assert_eq!(state.own_nickname, "NewGlobal");
    });
    p2p_app::db::reset_db_url();
}

// ── per-peer local nickname (n on a Peer Info tab) ─────────────────────

#[test]
fn test_nickname_key_branches_by_tab() {
    let mut settings = test_app_state();
    handle_nickname_key(&mut settings, &TabContent::Settings);
    assert!(settings.is_editing_nickname());
    assert!(!settings.is_editing_local_nickname());
    assert_eq!(settings.editing_nickname_peer, None);

    let mut peer_info = test_app_state();
    handle_nickname_key(
        &mut peer_info,
        &TabContent::PeerInfo("peer-abc".to_string()),
    );
    assert!(peer_info.is_editing_nickname());
    assert!(peer_info.is_editing_local_nickname());
    assert_eq!(peer_info.editing_nickname_peer.as_deref(), Some("peer-abc"));

    // Every other tab ignores `n` (it is either literal text or unused there).
    for tab in [
        TabContent::Chat,
        TabContent::Groups,
        TabContent::Log,
        TabContent::Contacts,
    ] {
        let mut s = test_app_state();
        handle_nickname_key(&mut s, &tab);
        assert!(!s.is_editing_nickname(), "no edit on {tab:?}");
        assert_eq!(s.editing_nickname_peer, None);
    }
}

/// The Settings editor starts from the current own nickname, with the cursor at
/// the end so typing edits the value instead of prepending to it.
#[test]
fn test_self_nickname_edit_prefills_current_value() {
    let mut s = test_app_state();
    s.own_nickname = "Current".to_string();

    s.begin_self_nickname_edit();

    assert!(s.is_editing_nickname());
    assert_eq!(s.editing_nickname_peer, None);
    assert_eq!(s.chat_input.lines().join(""), "Current");
    s.chat_input.insert_str("X");
    assert_eq!(s.chat_input.lines().join(""), "CurrentX");
}

/// The Peer Info editor starts from the explicit local alias only. A received
/// name or the name we present to that peer must not become an alias just by
/// opening (and submitting) the editor.
#[test]
fn test_local_nickname_edit_prefills_only_explicit_alias() {
    let mut s = test_app_state();
    s.own_nickname = "Global".to_string();
    s.self_nicknames_for_peers
        .insert("peer-alias".to_string(), "Presented".to_string());
    s.local_nicknames
        .insert("peer-alias".to_string(), "LocalAlias".to_string());
    s.self_nicknames_for_peers
        .insert("peer-bare".to_string(), "Presented".to_string());

    s.begin_local_nickname_edit("peer-alias".to_string());
    assert_eq!(s.chat_input.lines().join(""), "LocalAlias");
    s.chat_input.insert_str("X");
    assert_eq!(s.chat_input.lines().join(""), "LocalAliasX");

    // Enter without editing pops the dialog in Flutter; the TUI must not issue
    // a redundant write for the same alias.
    s.begin_local_nickname_edit("peer-alias".to_string());
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));
    assert!(!s.is_editing_local_nickname());
    assert_eq!(s.popup, None);
    assert_eq!(
        s.local_nicknames.get("peer-alias").map(String::as_str),
        Some("LocalAlias")
    );

    s.begin_local_nickname_edit("peer-bare".to_string());
    assert_eq!(
        s.chat_input.lines().join(""),
        "",
        "no alias must not inherit the presented or own nickname"
    );

    // An unchanged submit of an unset alias cancels without writing a row.
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));
    assert!(!s.is_editing_local_nickname());
    assert!(!s.local_nicknames.contains_key("peer-bare"));
}

#[tokio::test]
async fn test_n_key_on_peer_info_starts_local_nickname_edit() {
    let mut s = test_app_state();
    s.active_tab = s.dynamic_tabs.add_peer_info_tab("peer-abc".to_string());
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.is_editing_local_nickname());
    assert_eq!(s.editing_nickname_peer.as_deref(), Some("peer-abc"));
}

#[tokio::test]
async fn test_n_key_outside_nickname_tabs_stays_plain_input() {
    // On the broadcast Chat tab (input enabled) `n` must remain literal text,
    // never open an editor.
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_editing_nickname());
    assert_eq!(s.chat_input.lines().join(""), "n");
}

/// The global (Settings-tab) and per-peer "self nickname" paths used to bypass
/// the canonical validator entirely: they persisted whatever text was typed.
/// Invalid input must now keep the editor open with a hint, exactly like the
/// local-nickname path, and must not touch state or emit a nickname DM.
#[test]
fn test_nickname_submission_rejects_invalid_and_keeps_open() {
    let mut s = test_app_state();
    s.input_mode = p2p_app::InputMode::EditingNickname;
    s.own_nickname = "OldGlobal".to_string();
    s.chat_input.insert_str("bad name!");
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));

    assert!(
        s.is_editing_nickname(),
        "editor must stay open on invalid input"
    );
    assert_eq!(s.own_nickname, "OldGlobal", "nothing must be persisted");
    let popup = s.popup.as_deref().expect("popup");
    assert!(popup.contains("letters, numbers or dashes"));
    assert!(
        swarm_cmd_rx.try_recv().is_err(),
        "no nickname DM on invalid input"
    );
}

/// A valid global nickname is trimmed before validation/persistence, matching
/// Flutter's `ctrl.text.trim()` at the FRB boundary.
#[test]
fn test_nickname_submission_trims_valid_input() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("trim-nick.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut s = test_app_state();
    s.input_mode = p2p_app::InputMode::EditingNickname;
    s.chat_input.insert_str("  Good-Name  ");
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));

    assert!(!s.is_editing_nickname());
    assert_eq!(s.own_nickname, "Good-Name");
    assert_eq!(
        p2p_app::nickname::get_self_nickname().unwrap().as_deref(),
        Some("Good-Name")
    );
    p2p_app::db::reset_db_url();
}

#[test]
fn test_local_nickname_submission_rejects_invalid_and_keeps_open() {
    let mut s = test_app_state();
    s.input_mode = p2p_app::InputMode::EditingLocalNickname;
    s.editing_nickname_peer = Some("peer-x".to_string());
    s.chat_input.insert_str("bad name!");
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));

    // The editor stays open with the canonical-rule hint, nothing persisted.
    assert!(s.is_editing_local_nickname());
    let popup = s.popup.as_deref().expect("popup");
    assert!(popup.contains("letters, numbers or dashes"));
    assert!(!s.local_nicknames.contains_key("peer-x"));
}

#[test]
fn test_local_nickname_submission_empty_cancels() {
    let mut s = test_app_state();
    s.input_mode = p2p_app::InputMode::EditingLocalNickname;
    s.editing_nickname_peer = Some("peer-x".to_string());
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(handle_nickname_submission(&mut s, &swarm_cmd_tx));

    assert!(!s.is_editing_nickname());
    assert_eq!(s.editing_nickname_peer, None);
}

#[test]
fn test_local_nickname_submission_persists_and_updates_maps() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("local-nick.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut s = test_app_state();
        s.input_mode = p2p_app::InputMode::EditingLocalNickname;
        s.editing_nickname_peer = Some("peer-local".to_string());
        s.chat_input.insert_str("Bobby");
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        handle_nickname_submission(&mut s, &swarm_cmd_tx).await;

        assert!(!s.is_editing_nickname(), "editor closed on success");
        assert_eq!(
            s.local_nicknames.get("peer-local").map(String::as_str),
            Some("Bobby")
        );
        // Persisted under the canonical column (a Peer Info reload reads it).
        assert_eq!(
            p2p_app::nickname::get_peer_local_nickname("peer-local")
                .unwrap()
                .as_deref(),
            Some("Bobby")
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_local_nickname_persistence_failure_keeps_editor_open() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("local-nick-failure.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut state = test_app_state();
    state.input_mode = p2p_app::InputMode::EditingLocalNickname;
    state.editing_nickname_peer = Some("peer-local".to_string());
    state.chat_input.insert_str("Bobby");
    let moved_db_path = dir.path().join("local-nick-failure.saved");
    std::fs::rename(&db_path, &moved_db_path).expect("move database out of the way");
    std::fs::create_dir(&db_path).expect("make the DB path unavailable");
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(handle_nickname_submission(&mut state, &swarm_cmd_tx));

    assert!(state.is_editing_local_nickname());
    assert_eq!(state.chat_input.lines().join("\n"), "Bobby");
    assert!(
        state
            .popup
            .as_deref()
            .is_some_and(|popup| popup.contains("Failed to set local nickname")),
        "failure should be visible: {:?}",
        state.popup
    );
    assert!(!state.local_nicknames.contains_key("peer-local"));
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_esc_cancels_local_nickname_edit() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.input_mode = p2p_app::InputMode::EditingLocalNickname;
        s.editing_nickname_peer = Some("peer-x".to_string());
    }

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert!(!s.is_editing_nickname());
    assert_eq!(s.editing_nickname_peer, None);
}

// ── process_key_event: ESC + editing_nickname ─────────────────────────

#[tokio::test]
async fn test_esc_cancels_nickname_edit() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.input_mode = p2p_app::InputMode::EditingNickname;
        s.editing_nickname_peer = Some("p1".to_string());
    }

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert!(!s.is_editing_nickname());
    assert_eq!(s.editing_nickname_peer, None);
}

// ── process_key_event: Enter + editing_nickname ────────────────────────

#[test]
fn test_enter_during_nickname_edit_submits_nickname() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);
        let (render_tx, _) = mpsc::channel(1);
        {
            let mut s = state.lock().await;
            s.input_mode = p2p_app::InputMode::EditingNickname;
            s.editing_nickname_peer = Some("p1".to_string());
            s.chat_input.insert_str("NewNick");
        }

        let exited = process_input_event(
            InputEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        assert!(!exited);
        let s = state.lock().await;
        assert!(!s.is_editing_nickname());
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_prepare_nickname_update_returns_none_when_empty() {
    let state = test_app_state();
    let result = prepare_nickname_update(&state);
    assert!(result.is_none());
}

#[test]
fn test_prepare_nickname_update_global_nick() {
    let mut state = test_app_state();
    state.own_nickname = "Global".to_string();
    state.editing_nickname_peer = None;
    state.chat_input.insert_str("NewNick");
    let result = prepare_nickname_update(&state);
    assert_eq!(
        result,
        Some(("NewNick".to_string(), "Global".to_string(), None))
    );
}

#[test]
fn test_prepare_nickname_update_per_peer() {
    let mut state = test_app_state();
    state.own_nickname = "Global".to_string();
    state
        .self_nicknames_for_peers
        .insert("peer-1".to_string(), "PerPeer".to_string());
    state.editing_nickname_peer = Some("peer-1".to_string());
    state.chat_input.insert_str("NewNick");
    let result = prepare_nickname_update(&state);
    assert_eq!(
        result,
        Some((
            "NewNick".to_string(),
            "PerPeer".to_string(),
            Some("peer-1".to_string())
        ))
    );
}

#[test]
fn test_prepare_nickname_update_falls_back_to_own_nickname() {
    let mut state = test_app_state();
    state.own_nickname = "Global".to_string();
    state.editing_nickname_peer = Some("peer-1".to_string());
    state.chat_input.insert_str("NewNick");
    let result = prepare_nickname_update(&state);
    assert_eq!(
        result.as_ref().map(|(_, old, _)| old.as_str()),
        Some("Global")
    );
}

// ── e: expand/collapse device rows ──────────────────────────────────────

#[tokio::test]
async fn test_e_key_toggles_selected_contact_expansion() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.contacts = vec![p2p_app::contacts::ContactRow {
            contact_id: "bob".to_string(),
            is_user: false,
            display_name: "Bob".to_string(),
            device_count: 2,
            device_rows: vec![
                p2p_app::contacts::ContactDevice {
                    peer_id: "bob-d1".to_string(),
                    display_name: "Laptop".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                    first_seen: "s".to_string(),
                    last_seen: "l".to_string(),
                },
                p2p_app::contacts::ContactDevice {
                    peer_id: "bob-d2".to_string(),
                    display_name: "Phone".to_string(),
                    first_seen: "s".to_string(),
                    last_seen: "l".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                },
            ],
            first_seen: "s".to_string(),
            last_seen: "l".to_string(),
            dm_count: 3,
            broadcast_sent_to_peer: 2,
        }];
        s.peer_selection = 0;
        s.active_tab = 1; // Contacts tab
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let expand = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::empty());
    let _ = process_key_event(expand, &state, &swarm_cmd_tx, &render_tx).await;
    assert!(
        render_rx.recv().await.is_some(),
        "expected a re-render after expanding"
    );
    let s = state.lock().await;
    assert!(s.expanded_contact_ids.contains("bob"));
    assert_eq!(
        p2p_app::tui_helpers::contact_table_plan_len(&s.contacts, &s.expanded_contact_ids),
        3
    );
    drop(s);

    let _ = process_key_event(expand, &state, &swarm_cmd_tx, &render_tx).await;
    assert!(
        render_rx.recv().await.is_some(),
        "expected a re-render after collapsing"
    );
    let s = state.lock().await;
    assert_eq!(s.expanded_contact_ids.len(), 0);
    assert_eq!(
        p2p_app::tui_helpers::contact_table_plan_len(&s.contacts, &s.expanded_contact_ids),
        1
    );
}

#[tokio::test]
async fn test_i_key_on_device_row_opens_peer_info_for_exact_device() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.contacts = vec![p2p_app::contacts::ContactRow {
            contact_id: "bob".to_string(),
            is_user: false,
            display_name: "Bob".to_string(),
            device_count: 2,
            device_rows: vec![
                p2p_app::contacts::ContactDevice {
                    peer_id: "bob-d1".to_string(),
                    display_name: "Laptop".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                    first_seen: "s".to_string(),
                    last_seen: "l".to_string(),
                },
                p2p_app::contacts::ContactDevice {
                    peer_id: "bob-d2".to_string(),
                    display_name: "Phone".to_string(),
                    first_seen: "s".to_string(),
                    last_seen: "l".to_string(),
                    received_nickname: None,
                    local_nickname: None,
                },
            ],
            first_seen: "s".to_string(),
            last_seen: "l".to_string(),
            dm_count: 3,
            broadcast_sent_to_peer: 2,
        }];
        s.expanded_contact_ids.insert("bob".to_string());
        s.peer_selection = 2; // bob's second device row ("Phone", peer bob-d2)
        s.active_tab = 1; // Contacts tab
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);

    let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    let content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    match content {
        TabContent::PeerInfo(peer_id) => {
            assert_eq!(peer_id, "bob-d2");
        }
        other => panic!("expected PeerInfo(bob-d2), got: {other:?}"),
    }
}

// ── device-binding prompt (accept/decline) ─────────────────────────────────

fn prompt_state(peer: &str) -> AppState {
    let mut s = test_app_state();
    s.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
        device_id: peer.to_string(),
        device_pubkey: vec![0xAB, 0xCD],
    });
    s
}

#[tokio::test]
async fn test_device_binding_d_key_declines_prompt() {
    let state = Arc::new(Mutex::new(prompt_state("target-device")));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let s = state.lock().await;
    assert!(s.device_binding_prompt.is_none());
    assert!(render_rx.try_recv().is_ok());
}

#[tokio::test]
async fn test_device_binding_any_non_accept_key_declines_prompt() {
    let state = Arc::new(Mutex::new(prompt_state("target-device")));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.device_binding_prompt.is_none());
}

#[tokio::test]
async fn test_device_binding_esc_declines_prompt() {
    let state = Arc::new(Mutex::new(prompt_state("target-device")));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let s = state.lock().await;
    assert!(s.device_binding_prompt.is_none());
}

#[test]
#[serial]
fn test_device_binding_accept_mints_and_queues_claim() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().expect("db path").to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let state = Arc::new(Mutex::new(prompt_state("target-device")));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
        let (render_tx, _) = mpsc::channel(1);

        let exited = process_key_event(
            KeyEvent::new(KeyCode::Char('a'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
        assert!(!exited);

        let s = state.lock().await;
        assert!(s.device_binding_prompt.is_none(), "prompt consumed");
        assert!(
            s.own_user_devices
                .iter()
                .any(|(peer, _)| peer == "target-device"),
            "accepted device shows on the Settings list: {:?}",
            s.own_user_devices
        );
        drop(s);

        match swarm_cmd_rx.try_recv().expect("claim queued") {
            SwarmCommand::SendDeviceBinding { peer_id, request } => {
                assert_eq!(peer_id, "target-device");
                assert_eq!(request.kind, "claim");
            }
            other => panic!("expected SendDeviceBinding claim, got: {other:?}"),
        }
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

/// Build a verifiable invite for a test prompt. The responder in these tests is
/// the sender's own peer id so `queue_decision` sees a stored invite for the
/// local install; no wire traffic is involved.
fn signed_friend_invite(
    sender: &libp2p::identity::Keypair,
    target_peer_id: &str,
    request_id: &str,
) -> p2p_app::behavior::FriendRequest {
    let mut request = p2p_app::behavior::FriendRequest {
        kind: "invite".to_string(),
        request_id: request_id.to_string(),
        sender_peer_id: libp2p::PeerId::from_public_key(&sender.public()).to_string(),
        target_peer_id: target_peer_id.to_string(),
        display_label: Some("Alice".to_string()),
        user_id: None,
        decision: None,
        public_key: sender.public().encode_protobuf(),
        signature: Vec::new(),
        account_proof: None,
    };
    request.signature = sender
        .sign(&p2p_app::friend_request::signing_bytes(&request))
        .expect("sign friend invite");
    request
}

fn friend_prompt_state(request_id: &str, invite: &p2p_app::behavior::FriendRequest) -> AppState {
    let mut s = test_app_state();
    // The prompt lives on the invited install, never on the inviter's.
    s.local_peer_id = invite.target_peer_id.clone();
    let observed = invite
        .sender_peer_id
        .parse::<libp2p::PeerId>()
        .expect("valid sender id");
    let verified = p2p_app::friend_request::verify(invite, &observed).expect("valid invite");
    s.enqueue_friend_request(
        request_id.to_string(),
        invite.sender_peer_id.clone(),
        invite.display_label.clone(),
        p2p_app::friend_request::incoming_notice(&verified),
    );
    assert!(p2p_app::friend_request::store_incoming(invite));
    s
}

#[tokio::test]
async fn test_friend_request_d_key_declines_and_queues_decision() {
    let sender = libp2p::identity::Keypair::generate_ed25519();
    let target =
        libp2p::PeerId::from_public_key(&libp2p::identity::Keypair::generate_ed25519().public());
    let invite = signed_friend_invite(&sender, &target.to_string(), "tui-friend-decline");
    let state = Arc::new(Mutex::new(friend_prompt_state(
        "tui-friend-decline",
        &invite,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);

    match swarm_cmd_rx.try_recv().expect("decision queued") {
        SwarmCommand::RespondFriendRequest {
            request_id,
            responder,
            accepted,
        } => {
            assert_eq!(request_id, "tui-friend-decline");
            assert_eq!(responder, invite.sender_peer_id);
            assert!(!accepted);
        }
        other => panic!("expected RespondFriendRequest decision, got: {other:?}"),
    }
    let s = state.lock().await;
    assert!(s.friend_request_prompt.is_none(), "prompt consumed");
    assert!(s.peers.is_empty(), "a decline must not add a contact");
}

#[test]
#[serial]
fn test_friend_request_a_key_accepts_persists_and_queues_decision() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().expect("db path").to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let sender = libp2p::identity::Keypair::generate_ed25519();
    let sender_id = libp2p::PeerId::from_public_key(&sender.public()).to_string();
    let target = p2p_app::get_local_peer_id().expect("local peer");
    let invite = signed_friend_invite(&sender, &target.to_string(), "tui-friend-accept");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let state = Arc::new(Mutex::new(friend_prompt_state(
            "tui-friend-accept",
            &invite,
        )));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
        let (render_tx, _) = mpsc::channel(1);

        let exited = process_key_event(
            KeyEvent::new(KeyCode::Char('a'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
        assert!(!exited);

        match swarm_cmd_rx.try_recv().expect("decision queued") {
            SwarmCommand::RespondFriendRequest {
                request_id,
                responder,
                accepted,
            } => {
                assert_eq!(request_id, "tui-friend-accept");
                assert_eq!(responder, sender_id);
                assert!(accepted);
            }
            other => panic!("expected RespondFriendRequest decision, got: {other:?}"),
        }
        let s = state.lock().await;
        assert!(s.friend_request_prompt.is_none(), "prompt consumed");
        assert!(
            s.peers.iter().any(|p| p.peer_id == sender_id),
            "accepted friend appears immediately in Contacts"
        );
    });
    assert!(
        p2p_app::peers::load_peers()
            .expect("load peers")
            .iter()
            .any(|p| p.peer_id == sender_id),
        "acceptance is persisted through Rust, not just in TUI memory"
    );
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_ctrl_f_without_a_lookup_queues_nothing() {
    let mut initial = test_app_state();
    initial.active_tab = (0..initial.dynamic_tabs.total_tab_count())
        .find(|i| {
            matches!(
                initial.dynamic_tabs.tab_index_to_content(*i),
                TabContent::Settings
            )
        })
        .expect("Info tab exists");
    let mut session = KeySession::new(initial);

    session.press_ctrl_char('f').await;
    assert!(
        session.drain_commands().is_empty(),
        "an unlooked-up peer cannot receive an invite"
    );
    let s = session.state.lock().await;
    assert!(
        s.popup
            .as_deref()
            .is_some_and(|text| text.contains("Look up a peer ID")),
        "the popup explains why the invite was not sent"
    );
}

#[test]
#[serial]
fn test_ctrl_f_sends_a_signed_request_to_the_last_lookup() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().expect("db path").to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let target =
        libp2p::PeerId::from_public_key(&libp2p::identity::Keypair::generate_ed25519().public())
            .to_string();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut initial = test_app_state();
        initial.active_tab = (0..initial.dynamic_tabs.total_tab_count())
            .find(|i| {
                matches!(
                    initial.dynamic_tabs.tab_index_to_content(*i),
                    TabContent::Settings
                )
            })
            .expect("Info tab exists");
        initial.set_last_peer_lookup(target.clone());
        let mut session = KeySession::new(initial);

        session.press_ctrl_char('f').await;
        match session.drain_commands().first() {
            Some(SwarmCommand::SendFriendRequest { peer_id, request }) => {
                assert_eq!(peer_id, &target);
                assert_eq!(request.kind, "invite");
                assert_eq!(request.target_peer_id, target);
            }
            other => panic!("expected SendFriendRequest, got: {other:?}"),
        }
        let s = session.state.lock().await;
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|text| text.contains("Sent friend request")),
            "the popup reports the queued request"
        );
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_d_key_on_contacts_sends_device_intro() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().expect("db path").to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = test_app_state();
        state.contacts = vec![p2p_app::contacts::ContactRow {
            contact_id: "bob".to_string(),
            is_user: false,
            display_name: "Bob".to_string(),
            device_count: 1,
            device_rows: vec![p2p_app::contacts::ContactDevice {
                peer_id: "bob-d1".to_string(),
                display_name: "Laptop".to_string(),
                received_nickname: None,
                local_nickname: None,
                first_seen: "s".to_string(),
                last_seen: "l".to_string(),
            }],
            first_seen: "s".to_string(),
            last_seen: "l".to_string(),
            dm_count: 0,
            broadcast_sent_to_peer: 0,
        }];
        state.peer_selection = 0;
        state.active_tab = 1; // Contacts tab
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
        let (render_tx, _) = mpsc::channel(1);

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        match swarm_cmd_rx.try_recv().expect("intro queued") {
            SwarmCommand::SendDeviceBinding { peer_id, request } => {
                assert_eq!(peer_id, "bob-d1");
                assert_eq!(request.kind, "intro");
            }
            other => panic!("expected SendDeviceBinding intro, got: {other:?}"),
        }
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_d_key_on_peer_info_sends_device_intro() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().expect("db path").to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = test_app_state();
        state.active_tab = state.dynamic_tabs.add_peer_info_tab("bob-d1".to_string());
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
        let (render_tx, _) = mpsc::channel(1);

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        match swarm_cmd_rx.try_recv().expect("intro queued") {
            SwarmCommand::SendDeviceBinding { peer_id, request } => {
                assert_eq!(peer_id, "bob-d1");
                assert_eq!(request.kind, "intro");
            }
            other => panic!("expected SendDeviceBinding intro, got: {other:?}"),
        }
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_c_key_on_log_tab_clears_logs() {
    p2p_app::init_logging();
    p2p_app::clear_tui_logs();
    p2p_app::push_log("a line to be cleared");
    assert!(
        p2p_app::get_tui_logs()
            .iter()
            .any(|l| l.contains("a line to be cleared"))
    );

    let mut state = test_app_state();
    // With no dynamic tabs, Log is the first tab after the three fixed ones.
    state.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    assert_eq!(
        state.dynamic_tabs.tab_index_to_content(state.active_tab),
        TabContent::Log
    );
    let state = Arc::new(Mutex::new(state));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    });

    assert!(
        p2p_app::get_tui_logs().is_empty(),
        "Log tab `c` must clear the buffer"
    );
}

#[test]
#[serial]
fn test_ctrl_c_on_log_tab_copies_all_logs() {
    p2p_app::init_logging();
    p2p_app::clear_tui_logs();
    p2p_app::push_log("[INFO] alpha".to_string());
    p2p_app::push_log("[ERROR] beta".to_string());

    let mut state = test_app_state();
    state.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    assert_eq!(
        state.dynamic_tabs.tab_index_to_content(state.active_tab),
        TabContent::Log
    );
    let state = Arc::new(Mutex::new(state));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        let guard = state.lock().await;
        let payload = guard
            .pending_clipboard
            .last()
            .expect("clipboard payload queued");
        assert!(payload.contains("[INFO] alpha"), "{payload}");
        assert!(payload.contains("[ERROR] beta"), "{payload}");
        let alpha = payload.find("[INFO] alpha").expect("alpha position");
        let beta = payload.find("[ERROR] beta").expect("beta position");
        assert!(alpha < beta, "logs should preserve order: {payload}");
    });

    p2p_app::clear_tui_logs();
}

// ── call overlay (start / accept / decline / cancel / hang up) ─────────────

fn call_state(peer: &str, state: p2p_app::CallState) -> AppState {
    let mut s = test_app_state();
    s.call_session = Some(p2p_app::CallSession {
        call_id: "call-1".to_string(),
        device_id: peer.to_string(),
        state,
    });
    s
}

/// Ask for the queued call signal, asserting it is a `SendCallSignal`.
fn assert_send_call_signal(
    rx: &mut mpsc::Receiver<SwarmCommand>,
    expected_peer: &str,
    expected_kind: p2p_app::CallSignalKind,
) {
    match rx.try_recv().expect("call signal queued") {
        SwarmCommand::SendCallSignal { peer_id, signal } => {
            assert_eq!(peer_id, expected_peer);
            assert_eq!(signal.kind, expected_kind);
        }
        other => panic!("expected SendCallSignal, got: {other:?}"),
    }
}

/// The media session opens on accept (calls lane, US-044), pinning the peer and
/// call id before any frame can arrive.
fn assert_start_call_media(rx: &mut mpsc::Receiver<SwarmCommand>, expected_peer: &str) {
    match rx.try_recv().expect("start media command queued") {
        SwarmCommand::StartCallMedia { call_id, peer_id } => {
            assert_eq!(peer_id, expected_peer);
            assert_eq!(call_id, "call-1");
        }
        other => panic!("expected StartCallMedia, got: {other:?}"),
    }
}

/// Every hang-up path closes the media session so the swarm loop drops late
/// frames from the settled call (calls lane, US-044).
fn assert_stop_call_media(rx: &mut mpsc::Receiver<SwarmCommand>) {
    match rx.try_recv().expect("stop media command queued") {
        SwarmCommand::StopCallMedia => {}
        other => panic!("expected StopCallMedia, got: {other:?}"),
    }
}

#[tokio::test]
async fn test_c_key_on_contacts_starts_outgoing_call() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.contacts = vec![p2p_app::contacts::ContactRow {
            contact_id: "bob".to_string(),
            is_user: false,
            display_name: "Bob".to_string(),
            device_count: 1,
            device_rows: vec![p2p_app::contacts::ContactDevice {
                peer_id: "bob-d1".to_string(),
                display_name: "Laptop".to_string(),
                received_nickname: None,
                local_nickname: None,
                first_seen: "s".to_string(),
                last_seen: "l".to_string(),
            }],
            first_seen: "s".to_string(),
            last_seen: "l".to_string(),
            dm_count: 0,
            broadcast_sent_to_peer: 0,
        }];
        s.peer_selection = 0;
        s.active_tab = 1; // Contacts tab
    }
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.call_session.is_some());
    assert_eq!(s.call_session.as_ref().unwrap().device_id, "bob-d1");
    assert_eq!(
        s.call_session.as_ref().unwrap().state,
        p2p_app::CallState::Calling
    );
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::Invite);
}

#[tokio::test]
async fn test_c_key_does_not_open_call_when_invite_cannot_be_queued() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_peer_info_tab("bob-d1".to_string());
    }
    let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
    drop(swarm_cmd_rx);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(
        s.call_session.is_none(),
        "failed invite must not create a call"
    );
    assert!(
        s.popup
            .as_deref()
            .is_some_and(|popup| popup.contains("Failed to start call")),
        "failure should be visible: {:?}",
        s.popup
    );
}

#[tokio::test]
async fn test_c_key_on_peer_info_starts_outgoing_call() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = s.dynamic_tabs.add_peer_info_tab("bob-d1".to_string());
    }
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.call_session.is_some());
    assert_eq!(s.call_session.as_ref().unwrap().device_id, "bob-d1");
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::Invite);
}

#[tokio::test]
async fn test_call_overlay_a_accepts_ringing() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Ringing,
    )));
    // Accept queues both the signal and the media start; capacity 1 would
    // deadlock the second `send().await` (the swarm loop drains continuously
    // in production, but this test drives the processor directly).
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('a'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.call_session.as_ref().unwrap().state,
        p2p_app::CallState::InCall
    );
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::Accept);
    assert_start_call_media(&mut swarm_cmd_rx, "bob-d1");
}

#[tokio::test]
async fn test_call_overlay_any_key_declines_ringing() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Ringing,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let s = state.lock().await;
    assert!(s.call_session.is_none(), "session cleared after decline");
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::Reject);
}

#[tokio::test]
async fn test_call_overlay_esc_declines_ringing() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Ringing,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited, "Esc declines a ring, it does not exit");
    let s = state.lock().await;
    assert!(s.call_session.is_none());
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::Reject);
}

#[tokio::test]
async fn test_call_overlay_c_cancels_calling() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Calling,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert!(s.call_session.is_none());
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::End);
    assert_stop_call_media(&mut swarm_cmd_rx);
}

#[tokio::test]
async fn test_call_overlay_esc_cancels_calling() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Calling,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert!(s.call_session.is_none());
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::End);
    assert_stop_call_media(&mut swarm_cmd_rx);
}

#[tokio::test]
async fn test_call_overlay_typing_ignored_while_calling() {
    let state = Arc::new(Mutex::new(call_state(
        "bob-d1",
        p2p_app::CallState::Calling,
    )));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert!(s.call_session.is_some(), "ignored key keeps the call");
    assert_eq!(
        s.call_session.as_ref().unwrap().state,
        p2p_app::CallState::Calling
    );
    drop(s);
    assert!(swarm_cmd_rx.try_recv().is_err(), "no signal sent");
}

#[tokio::test]
async fn test_call_overlay_esc_hangs_up_incall() {
    let state = Arc::new(Mutex::new(call_state("bob-d1", p2p_app::CallState::InCall)));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert!(s.call_session.is_none());
    drop(s);
    assert_send_call_signal(&mut swarm_cmd_rx, "bob-d1", p2p_app::CallSignalKind::End);
    assert_stop_call_media(&mut swarm_cmd_rx);
}

#[tokio::test]
async fn test_call_overlay_ctrl_q_quits_during_call() {
    let state = Arc::new(Mutex::new(call_state("bob-d1", p2p_app::CallState::InCall)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(exited, "Ctrl+Q still exits during a call");
}

// ── group leave (d key + confirmation) ─────────────────────────────────────

fn group_summary(group_id: &str, name: &str) -> p2p_app::groups::GroupSummary {
    p2p_app::groups::GroupSummary {
        group: p2p_app::generated::models_queryable::Group {
            id: 1,
            group_id: group_id.to_string(),
            display_name: name.to_string(),
            is_private: 0,
            created_at: chrono::NaiveDateTime::default(),
        },
        member_count: 2,
    }
}

/// A state sitting on the Groups list with one group and nothing else armed.
fn groups_tab_state(group_id: &str, name: &str) -> AppState {
    let mut s = test_app_state();
    s.group_summaries = vec![group_summary(group_id, name)];
    s.group_selection = 0;
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT - 1; // the Groups list
    s
}

#[tokio::test]
async fn test_group_d_key_arms_leave_confirmation() {
    let state = Arc::new(Mutex::new(groups_tab_state("g-1", "Team")));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    let prompt = s.group_leave_prompt.as_ref().expect("prompt armed");
    assert_eq!(prompt.group_id, "g-1");
    assert_eq!(prompt.display_name, "Team");
    drop(s);
    assert!(render_rx.try_recv().is_ok(), "prompt triggers a redraw");
}

#[tokio::test]
async fn test_group_leave_any_other_key_cancels() {
    let mut s = groups_tab_state("g-1", "Team");
    s.begin_group_leave("g-1".to_string(), "Team".to_string());
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.group_leave_prompt.is_none(), "cancelled");
    assert_eq!(s.group_summaries.len(), 1, "nothing deleted");
    drop(s);
    assert!(swarm_cmd_rx.try_recv().is_err(), "no unsubscribe sent");
}

#[tokio::test]
async fn test_group_leave_esc_cancels_without_returning_to_chat() {
    let mut s = groups_tab_state("g-1", "Team");
    s.begin_group_leave("g-1".to_string(), "Team".to_string());
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.group_leave_prompt.is_none());
    assert_eq!(
        s.active_tab,
        p2p_app::tui_tabs::FIXED_TAB_COUNT - 1,
        "Esc only cancels the prompt, it does not jump back to Chat"
    );
}

#[test]
#[serial]
fn test_group_leave_confirmation_deletes_and_unsubscribes() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("group-leave.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let group = p2p_app::groups::create_public_group("Team Rocket").expect("create group");
        let group_id = group.group_id.clone();

        let mut s = groups_tab_state(&group_id, "Team Rocket");
        s.reload_group_summaries();
        // The group also has an open chat tab (so leaving must close it).
        s.dynamic_tabs
            .add_group_tab(group_id.clone(), "Team Rocket".to_string());
        s.group_messages.insert(
            group_id.clone(),
            std::collections::VecDeque::from(["hi".to_string()]),
        );
        s.begin_group_leave(group_id.clone(), "Team Rocket".to_string());

        let state = Arc::new(Mutex::new(s));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _) = mpsc::channel(1);

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        // Local rows gone (the DB side of "leave group").
        assert!(
            p2p_app::groups::find_group(&group_id)
                .expect("lookup")
                .is_none(),
            "group row deleted"
        );
        // And we stop receiving its traffic.
        match swarm_cmd_rx.try_recv() {
            Ok(SwarmCommand::UnsubscribeGroup { group_id: id }) => {
                assert_eq!(id, group_id);
            }
            other => panic!("expected UnsubscribeGroup, got {other:?}"),
        }

        let s = state.lock().await;
        assert!(s.group_leave_prompt.is_none(), "prompt consumed");
        assert_eq!(
            s.popup.as_deref(),
            Some("Left group \"Team Rocket\"."),
            "successful leave shows confirmation"
        );
        assert!(
            s.group_summaries
                .iter()
                .all(|g| g.group.group_id != group_id),
            "list refreshed without the group"
        );
        assert!(
            s.dynamic_tabs.get_group_tab(&group_id).is_none(),
            "chat tab closed"
        );
        assert!(
            !s.group_messages.contains_key(&group_id),
            "in-memory history dropped so a re-join starts clean"
        );
    });
}

#[test]
#[serial]
fn test_group_leave_failure_keeps_confirmation_for_retry() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("group-leave-failure.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let group = p2p_app::groups::create_public_group("Retry Team").expect("create group");
        let group_id = group.group_id.clone();
        let mut s = groups_tab_state(&group_id, "Retry Team");
        s.reload_group_summaries();
        s.begin_group_leave(group_id.clone(), "Retry Team".to_string());

        let state = Arc::new(Mutex::new(s));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _) = mpsc::channel(1);

        let moved_db_path = dir.path().join("group-leave-failure.saved");
        std::fs::rename(&db_path, &moved_db_path).expect("move database out of the way");
        std::fs::create_dir(&db_path).expect("make the DB path unavailable");

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        let s = state.lock().await;
        let prompt = s
            .group_leave_prompt
            .as_ref()
            .expect("failed leave keeps confirmation open");
        assert_eq!(prompt.group_id, group_id);
        assert_eq!(prompt.display_name, "Retry Team");
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Failed to leave group")),
            "failure should be visible: {:?}",
            s.popup
        );
        assert!(
            swarm_cmd_rx.try_recv().is_err(),
            "failed leave is not unsubscribed"
        );
    });
}

// ── reply drafts (Ctrl+R capture, Esc clear) ─────────────────────────────

fn reply_state() -> AppState {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [Alice] older line".to_string(),
        sender_peer_id: Some("peer-a".to_string()),
    });
    s.message_ids.push_back(Some("reply-wire".to_string()));
    s
}

#[tokio::test]
async fn test_ctrl_r_captures_the_newest_replyable_line() {
    let state = Arc::new(Mutex::new(reply_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    let reply = s.reply_draft(&TabContent::Chat).expect("draft armed");
    assert_eq!(reply.msg_id, "reply-wire");
    assert_eq!(reply.sender, "Alice");
    assert_eq!(reply.preview, "older line");
}

#[tokio::test]
async fn test_esc_clears_a_reply_draft_before_returning_to_chat() {
    let mut s = reply_state();
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT; // the DM tab
    let dm = TabContent::Direct("peer-dm".to_string());
    s.dm_messages.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from(["12:01 [Bob] dm line".to_string()]),
    );
    s.dm_message_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some("dm-wire".to_string())]),
    );
    assert!(s.begin_reply(&dm).is_some());
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.reply_draft(&dm).is_none());
    assert_eq!(s.active_tab, p2p_app::tui_tabs::FIXED_TAB_COUNT);
}

#[tokio::test]
async fn test_esc_clears_a_reply_draft_on_group_tab() {
    let mut s = test_app_state();
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    let group = TabContent::GroupChat("g-1".to_string());
    s.group_messages.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from(["12:01 [Bob] group line".to_string()]),
    );
    s.group_message_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([Some("grp-wire".to_string())]),
    );
    assert!(s.begin_reply(&group).is_some());
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.reply_draft(&group).is_none());
    assert_eq!(s.active_tab, group_tab);
}

// ── local-only sent-message deletion (Del key + confirmation) ────────────

fn delete_key() -> KeyEvent {
    KeyEvent::new(KeyCode::Delete, KeyModifiers::empty())
}

fn confirm_key() -> KeyEvent {
    KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty())
}

fn sent_broadcast_state(db_id: i32) -> AppState {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [TestUser] delete me".to_string(),
        sender_peer_id: None,
    });
    s.message_ids.push_back(Some("wire-1".to_string()));
    s.message_db_ids.push_back(Some(db_id));
    s
}

#[tokio::test]
async fn test_delete_key_on_chat_arms_confirmation_for_newest_sent() {
    let state = Arc::new(Mutex::new(sent_broadcast_state(5)));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    assert!(!exited);
    let s = state.lock().await;
    let prompt = s.delete_message_prompt.as_ref().expect("prompt armed");
    assert_eq!(prompt.message_id, 5);
    assert!(!prompt.is_group);
    assert!(prompt.preview.contains("delete me"));
    assert_eq!(prompt.tab_content, TabContent::Chat);
}

#[tokio::test]
async fn test_delete_key_without_sent_message_on_dm_tab_shows_noop_popup() {
    let mut s = test_app_state();
    let tab = s.dynamic_tabs.add_dm_tab("peer-empty".to_string());
    s.active_tab = tab;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_without_sent_message_on_group_tab_shows_noop_popup() {
    let mut s = test_app_state();
    let tab = s
        .dynamic_tabs
        .add_group_tab("g-empty".to_string(), "Group".to_string());
    s.active_tab = tab;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_without_sent_message_shows_noop_popup() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_ctrl_e_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [Peer] incoming only".to_string(),
        sender_peer_id: Some("peer-remote".to_string()),
    });
    s.message_ids.push_back(Some("incoming-wire".to_string()));
    s.message_db_ids.push_back(None);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(!s.is_editing_message());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to edit in this conversation")
    );
}

#[tokio::test]
async fn test_ctrl_e_on_dm_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    let dm_tab = s.dynamic_tabs.add_dm_tab("peer-incoming".to_string());
    s.active_tab = dm_tab;
    s.dm_messages.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from(["12:00 [Peer] incoming only".to_string()]),
    );
    s.dm_message_ids.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from([Some("dm-incoming-wire".to_string())]),
    );
    s.dm_message_db_ids.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from([None]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(!s.is_editing_message());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to edit in this conversation")
    );
}

#[tokio::test]
async fn test_ctrl_e_on_group_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    let tab = s
        .dynamic_tabs
        .add_group_tab("g-incoming".to_string(), "Group".to_string());
    s.active_tab = tab;
    s.group_messages.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from(["12:00 [Peer] incoming only".to_string()]),
    );
    s.group_message_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([Some("group-incoming-wire".to_string())]),
    );
    s.group_message_db_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([None]),
    );
    s.group_message_device_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([Some("peer-remote".to_string())]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(!s.is_editing_message());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to edit in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [Peer] incoming only".to_string(),
        sender_peer_id: Some("peer-remote".to_string()),
    });
    s.message_ids.push_back(Some("incoming-wire".to_string()));
    s.message_db_ids.push_back(None);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_on_dm_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    let dm_tab = s.dynamic_tabs.add_dm_tab("peer-incoming".to_string());
    s.active_tab = dm_tab;
    s.dm_messages.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from(["12:00 [Peer] incoming only".to_string()]),
    );
    s.dm_message_ids.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from([Some("dm-incoming-wire".to_string())]),
    );
    s.dm_message_db_ids.insert(
        "peer-incoming".to_string(),
        std::collections::VecDeque::from([None]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_on_group_with_only_incoming_message_shows_noop_popup() {
    let mut s = test_app_state();
    let tab = s
        .dynamic_tabs
        .add_group_tab("g-incoming".to_string(), "Group".to_string());
    s.active_tab = tab;
    s.group_messages.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from(["12:00 [Peer] incoming only".to_string()]),
    );
    s.group_message_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([Some("group-incoming-wire".to_string())]),
    );
    s.group_message_db_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([None]),
    );
    s.group_message_device_ids.insert(
        "g-incoming".to_string(),
        std::collections::VecDeque::from([Some("peer-remote".to_string())]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("No sent message to delete in this conversation")
    );
}

#[tokio::test]
async fn test_delete_key_arms_prompt_on_dm_and_group_tabs() {
    let mut s = sent_broadcast_state(7);
    let dm_tab = s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = dm_tab;
    s.dm_messages.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from(["dm text".to_string()]),
    );
    s.dm_message_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some("dm-wire".to_string())]),
    );
    s.dm_message_db_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some(9)]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
    let prompt = state.lock().await.delete_message_prompt.clone().unwrap();
    assert_eq!(prompt.message_id, 9);
    assert_eq!(prompt.tab_content, TabContent::Direct("peer-dm".into()));

    let mut s = state.lock().await;
    s.cancel_delete_message();
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    s.group_messages.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from(["group text".to_string()]),
    );
    s.group_message_ids
        .insert("g-1".to_string(), std::collections::VecDeque::from([None]));
    s.group_message_db_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([Some(11)]),
    );
    s.group_message_device_ids
        .insert("g-1".to_string(), std::collections::VecDeque::from([None]));
    drop(s);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
    let prompt = state.lock().await.delete_message_prompt.clone().unwrap();
    assert_eq!(prompt.message_id, 11);
    assert!(prompt.is_group);
    assert_eq!(prompt.tab_content, TabContent::GroupChat("g-1".into()));
}

#[tokio::test]
async fn test_delete_key_is_noop_outside_chat_tabs() {
    let mut s = sent_broadcast_state(5);
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT - 1; // Groups list
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_prompt_unrelated_key_cancels_without_deleting() {
    let mut s = sent_broadcast_state(5);
    s.begin_delete_message(5, false, "delete me".into(), TabContent::Chat);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_key_then_n_cancels_without_deleting() {
    let s = sent_broadcast_state(5);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
    assert!(state.lock().await.delete_message_prompt.is_some());

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_key_while_prompt_active_cancels_without_deleting() {
    let s = sent_broadcast_state(5);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
    assert!(state.lock().await.delete_message_prompt.is_some());

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_prompt_n_cancels_without_deleting() {
    let mut s = sent_broadcast_state(5);
    s.begin_delete_message(5, false, "delete me".into(), TabContent::Chat);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_key_then_esc_cancels_without_deleting() {
    let s = sent_broadcast_state(5);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
    assert!(state.lock().await.delete_message_prompt.is_some());

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

#[tokio::test]
async fn test_delete_prompt_esc_cancels_without_leaving_tab() {
    let mut s = sent_broadcast_state(5);
    let dm_tab = s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = dm_tab;
    s.begin_delete_message(5, false, "delete me".into(), TabContent::Chat);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.delete_message_prompt.is_none());
    assert_eq!(s.active_tab, dm_tab);
    assert_eq!(
        s.message_db_ids,
        std::collections::VecDeque::from([Some(5)])
    );
}

fn with_local_delete_db(f: impl FnOnce()) {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("delete.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    f();

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

fn saved_broadcast_meta() -> p2p_app::MessageMeta {
    p2p_app::MessageMeta {
        sender_nickname: Some("TestUser".to_string()),
        msg_id: Some("wire-1".to_string()),
        sent_at: Some(p2p_app::current_timestamp()),
        attachment: None,
        reply_to: None,
        encrypted: false,
    }
}

#[test]
#[serial]
fn test_delete_confirmation_tombstones_db_and_removes_broadcast_line() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete me",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = sent_broadcast_state(saved.id);
            s.begin_delete_message(saved.id, false, "delete me".into(), TabContent::Chat);
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, mut render_rx) = mpsc::channel(4);

            let exited = process_key_event(confirm_key(), &state, &swarm_cmd_tx, &render_tx).await;

            assert!(!exited);
            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "history loader must skip the tombstone"
            );
            assert!(swarm_cmd_rx.try_recv().is_err(), "delete is local-only");
            assert!(render_rx.try_recv().is_ok(), "confirmation triggers redraw");

            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
            assert_eq!(s.message_ids.len(), 0);
            assert_eq!(s.message_db_ids.len(), 0);
            assert!(s.popup.is_none());
        });
    });
}

#[test]
fn test_delete_key_then_n_cancels_dm_delete() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm n delete",
                Some("peer-n-dm"),
                "test-net",
                true,
                Some("peer-n-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-n-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-n-dm".to_string(),
                std::collections::VecDeque::from(["dm n delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-n-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-n-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-n-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let loaded = p2p_app::mobile_node::load_dm_messages("peer-n-dm".to_string(), 10)
                .expect("reload");
            assert_eq!(loaded.len(), 1, "n should cancel DM delete");
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-n-dm"].len(), 1);
        });
    });
}

#[test]
fn test_delete_key_then_esc_cancels_dm_delete() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm esc delete",
                Some("peer-esc-dm"),
                "test-net",
                true,
                Some("peer-esc-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-esc-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-esc-dm".to_string(),
                std::collections::VecDeque::from(["dm esc delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-esc-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-esc-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-esc-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let loaded = p2p_app::mobile_node::load_dm_messages("peer-esc-dm".to_string(), 10)
                .expect("reload");
            assert_eq!(loaded.len(), 1, "Esc should cancel DM delete");
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-esc-dm"].len(), 1);
        });
    });
}

#[test]
fn test_delete_key_then_enter_deletes_sent_dm_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm enter flow delete",
                Some("peer-enter-flow-dm"),
                "test-net",
                true,
                Some("peer-enter-flow-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-enter-flow-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-enter-flow-dm".to_string(),
                std::collections::VecDeque::from(["dm enter flow delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-enter-flow-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-enter-flow-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-enter-flow-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::mobile_node::load_dm_messages("peer-enter-flow-dm".to_string(), 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then Enter should remove the sent DM message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-enter-flow-dm"].len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_y_deletes_sent_dm_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm flow delete",
                Some("peer-flow-dm"),
                "test-net",
                true,
                Some("peer-flow-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-flow-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-flow-dm".to_string(),
                std::collections::VecDeque::from(["dm flow delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-flow-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-flow-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-flow-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::mobile_node::load_dm_messages("peer-flow-dm".to_string(), 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then y should remove the sent DM message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-flow-dm"].len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_y_key_for_dm() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm y delete",
                Some("peer-y-dm"),
                "test-net",
                true,
                Some("peer-y-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-y-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-y-dm".to_string(),
                std::collections::VecDeque::from(["dm y delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-y-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-y-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-y-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.begin_delete_message(
                saved.id,
                false,
                "dm y delete".into(),
                TabContent::Direct("peer-y-dm".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::mobile_node::load_dm_messages("peer-y-dm".to_string(), 10)
                    .expect("reload")
                    .is_empty(),
                "y should confirm DM local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-y-dm"].len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_enter_key_for_dm() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm enter delete",
                Some("peer-enter-dm"),
                "test-net",
                true,
                Some("peer-enter-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-enter-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-enter-dm".to_string(),
                std::collections::VecDeque::from(["dm enter delete".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-enter-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-enter-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-enter-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.begin_delete_message(
                saved.id,
                false,
                "dm enter delete".into(),
                TabContent::Direct("peer-enter-dm".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::mobile_node::load_dm_messages("peer-enter-dm".to_string(), 10)
                    .expect("reload")
                    .is_empty(),
                "Enter should confirm DM local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.dm_messages["peer-enter-dm"].len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_n_cancels_group_delete() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-n",
                "group n delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-n-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-n".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-n".to_string(),
                std::collections::VecDeque::from(["group n delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-n".to_string(),
                std::collections::VecDeque::from([Some("group-n-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-n".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids
                .insert("g-n".to_string(), std::collections::VecDeque::from([None]));
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let loaded = p2p_app::groups::load_group_messages("g-n", 10).expect("reload");
            assert_eq!(loaded.len(), 1, "n should cancel group delete");
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-n"].len(), 1);
        });
    });
}

#[test]
fn test_delete_key_then_esc_cancels_group_delete() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-esc",
                "group esc delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-esc-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-esc".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-esc".to_string(),
                std::collections::VecDeque::from(["group esc delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-esc".to_string(),
                std::collections::VecDeque::from([Some("group-esc-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-esc".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-esc".to_string(),
                std::collections::VecDeque::from([None]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let loaded = p2p_app::groups::load_group_messages("g-esc", 10).expect("reload");
            assert_eq!(loaded.len(), 1, "Esc should cancel group delete");
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-esc"].len(), 1);
        });
    });
}

#[test]
#[serial]
fn test_delete_message_failure_keeps_confirmation_for_retry() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("delete-fail.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let saved = p2p_app::save_message_with_meta(
            "dm delete fail",
            Some("peer-fail-dm"),
            "test-net",
            true,
            Some("peer-fail-dm"),
            saved_broadcast_meta(),
        )
        .expect("save dm message");
        p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

        let mut s = test_app_state();
        let tab = s.dynamic_tabs.add_dm_tab("peer-fail-dm".to_string());
        s.active_tab = tab;
        s.dm_messages.insert(
            "peer-fail-dm".to_string(),
            std::collections::VecDeque::from(["dm delete fail".to_string()]),
        );
        s.dm_message_ids.insert(
            "peer-fail-dm".to_string(),
            std::collections::VecDeque::from([Some("dm-fail-wire".to_string())]),
        );
        s.dm_message_db_ids.insert(
            "peer-fail-dm".to_string(),
            std::collections::VecDeque::from([Some(saved.id)]),
        );
        let state = Arc::new(Mutex::new(s));
        let (swarm_cmd_tx, _) = mpsc::channel(4);
        let (render_tx, _) = mpsc::channel(4);

        let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
        assert!(state.lock().await.delete_message_prompt.is_some());

        let moved_db_path = dir.path().join("delete-fail.db.saved");
        std::fs::rename(&db_path, &moved_db_path).expect("move db out of the way");
        std::fs::create_dir(&db_path).expect("block db path");

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        let s = state.lock().await;
        let prompt = s
            .delete_message_prompt
            .as_ref()
            .expect("failed delete keeps confirmation open");
        assert_eq!(prompt.message_id, saved.id);
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Could not delete message")),
            "failure should be visible: {:?}",
            s.popup
        );
        drop(s);

        // Restore the DB path so the lock reset below can clean up.
        std::fs::remove_dir(&db_path).expect("remove blocking dir");
        std::fs::rename(&moved_db_path, &db_path).expect("restore db");
    });

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
fn test_delete_key_then_enter_deletes_sent_group_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-flow-enter",
                "group enter flow delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-flow-enter-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-flow-enter".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-flow-enter".to_string(),
                std::collections::VecDeque::from(["group enter flow delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-flow-enter".to_string(),
                std::collections::VecDeque::from([Some("group-flow-enter-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-flow-enter".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-flow-enter".to_string(),
                std::collections::VecDeque::from([None]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::groups::load_group_messages("g-flow-enter", 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then Enter should remove the sent group message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-flow-enter"].len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_y_deletes_sent_group_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-flow",
                "group flow delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-flow-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-flow".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-flow".to_string(),
                std::collections::VecDeque::from(["group flow delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-flow".to_string(),
                std::collections::VecDeque::from([Some("group-flow-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-flow".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-flow".to_string(),
                std::collections::VecDeque::from([None]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::groups::load_group_messages("g-flow", 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then y should remove the sent group message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-flow"].len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_y_key_for_group() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-y",
                "group y delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-y-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-y".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-y".to_string(),
                std::collections::VecDeque::from(["group y delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-y".to_string(),
                std::collections::VecDeque::from([Some("group-y-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-y".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids
                .insert("g-y".to_string(), std::collections::VecDeque::from([None]));
            s.begin_delete_message(
                saved.id,
                true,
                "group y delete".into(),
                TabContent::GroupChat("g-y".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::groups::load_group_messages("g-y", 10)
                    .expect("reload")
                    .is_empty(),
                "y should confirm group local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-y"].len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_enter_key_for_group() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-enter",
                "group enter delete",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-enter-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-enter".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-enter".to_string(),
                std::collections::VecDeque::from(["group enter delete".to_string()]),
            );
            s.group_message_ids.insert(
                "g-enter".to_string(),
                std::collections::VecDeque::from([Some("group-enter-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-enter".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-enter".to_string(),
                std::collections::VecDeque::from([None]),
            );
            s.begin_delete_message(
                saved.id,
                true,
                "group enter delete".into(),
                TabContent::GroupChat("g-enter".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::groups::load_group_messages("g-enter", 10)
                    .expect("reload")
                    .is_empty(),
                "Enter should confirm group local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.group_messages["g-enter"].len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_enter_deletes_sent_broadcast_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete via enter flow",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let state = Arc::new(Mutex::new(sent_broadcast_state(saved.id)));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then Enter should remove the sent broadcast message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_uppercase_y_deletes_sent_broadcast_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete via upper Y",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let state = Arc::new(Mutex::new(sent_broadcast_state(saved.id)));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('Y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then Y should remove the sent broadcast message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
        });
    });
}

#[test]
fn test_delete_key_then_y_deletes_sent_broadcast_message() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete via flow",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let state = Arc::new(Mutex::new(sent_broadcast_state(saved.id)));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(delete_key(), &state, &swarm_cmd_tx, &render_tx).await;
            assert!(state.lock().await.delete_message_prompt.is_some());

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "Delete then y should remove the sent broadcast message"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_y_key() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete me y",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = sent_broadcast_state(saved.id);
            s.begin_delete_message(saved.id, false, "delete me y".into(), TabContent::Chat);
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "y should confirm local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
        });
    });
}

#[test]
fn test_delete_confirmation_accepts_enter_key() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete me",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = sent_broadcast_state(saved.id);
            s.begin_delete_message(saved.id, false, "delete me".into(), TabContent::Chat);
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            assert!(
                p2p_app::load_messages("test-net", 10)
                    .expect("reload")
                    .is_empty(),
                "Enter should confirm local delete"
            );
            let s = state.lock().await;
            assert!(s.delete_message_prompt.is_none());
            assert_eq!(s.messages.len(), 0);
        });
    });
}

#[tokio::test]
async fn test_bare_e_still_types_in_the_chat_composer() {
    let state = Arc::new(Mutex::new(sent_broadcast_state(5)));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(!process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await);

    let s = state.lock().await;
    assert!(
        !s.is_editing_message(),
        "a printable key must never open the editor"
    );
    assert_eq!(s.chat_input.lines(), ["e"]);
}

#[test]
#[serial]
fn test_ctrl_e_and_enter_replace_db_body_without_swarm_traffic() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "delete me",
                None,
                "test-net",
                false,
                None,
                saved_broadcast_meta(),
            )
            .expect("save message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let state = Arc::new(Mutex::new(sent_broadcast_state(saved.id)));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let edit_key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
            assert!(!process_key_event(edit_key, &state, &swarm_cmd_tx, &render_tx).await);
            {
                let s = state.lock().await;
                assert!(s.is_editing_message());
                assert_eq!(s.chat_input.lines(), ["delete me"]);
            }

            {
                let mut s = state.lock().await;
                s.begin_edit_message(saved.id, false, "new body".to_string(), TabContent::Chat);
            }
            let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
            assert!(!process_key_event(enter, &state, &swarm_cmd_tx, &render_tx).await);

            let loaded = p2p_app::load_messages("test-net", 10).expect("reload");
            assert_eq!(loaded.len(), 1);
            assert_eq!(loaded[0].content, "new body");
            assert!(swarm_cmd_rx.try_recv().is_err(), "edit is local-only");

            let s = state.lock().await;
            assert!(!s.is_editing_message());
            assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
            assert_eq!(s.messages[0].text, "12:00 [TestUser] new body (edited)");
        });
    });
}

#[tokio::test]
async fn test_esc_cancels_message_edit_without_mutating_state() {
    let mut s = sent_broadcast_state(5);
    s.select_message(&TabContent::Chat, 0);
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let edit_key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert!(!process_key_event(edit_key, &state, &swarm_cmd_tx, &render_tx).await);
    {
        let s = state.lock().await;
        assert!(s.is_editing_message());
        assert_eq!(s.chat_input.lines(), ["delete me"]);
    }

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert!(!s.is_editing_message());
    assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
    assert_eq!(s.chat_input.lines().join(""), "");
    assert_eq!(s.messages[0].text, "12:00 [TestUser] delete me");
    assert!(swarm_cmd_rx.try_recv().is_err(), "cancel is local-only");
}

#[test]
#[serial]
fn test_ctrl_e_and_enter_replace_dm_db_body_without_swarm_traffic() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm original",
                Some("peer-edit-dm"),
                "test-net",
                true,
                Some("peer-edit-dm"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-edit-dm".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-edit-dm".to_string(),
                std::collections::VecDeque::from(["12:00 [TestUser] dm original".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-edit-dm".to_string(),
                std::collections::VecDeque::from([Some("dm-edit-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-edit-dm".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let edit_key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
            assert!(!process_key_event(edit_key, &state, &swarm_cmd_tx, &render_tx).await);
            {
                let s = state.lock().await;
                assert!(s.is_editing_message());
                assert_eq!(s.chat_input.lines(), ["dm original"]);
            }

            {
                let mut s = state.lock().await;
                s.begin_edit_message(
                    saved.id,
                    false,
                    "dm edited".to_string(),
                    TabContent::Direct("peer-edit-dm".to_string()),
                );
            }
            let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
            assert!(!process_key_event(enter, &state, &swarm_cmd_tx, &render_tx).await);

            let loaded = p2p_app::mobile_node::load_dm_messages("peer-edit-dm".to_string(), 10)
                .expect("reload");
            assert_eq!(loaded.len(), 1);
            assert_eq!(loaded[0].content, "dm edited");
            assert!(swarm_cmd_rx.try_recv().is_err(), "edit is local-only");

            let s = state.lock().await;
            assert!(!s.is_editing_message());
            assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
            assert_eq!(
                s.dm_messages["peer-edit-dm"][0],
                "12:00 [TestUser] dm edited (edited)"
            );
        });
    });
}

#[test]
#[serial]
fn test_ctrl_e_and_enter_replace_group_db_body_without_swarm_traffic() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-edit",
                "group original",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-edit-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-edit".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-edit".to_string(),
                std::collections::VecDeque::from(["12:00 [TestUser] group original".to_string()]),
            );
            s.group_message_ids.insert(
                "g-edit".to_string(),
                std::collections::VecDeque::from([Some("group-edit-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-edit".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-edit".to_string(),
                std::collections::VecDeque::from([None]),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let edit_key = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
            assert!(!process_key_event(edit_key, &state, &swarm_cmd_tx, &render_tx).await);
            {
                let s = state.lock().await;
                assert!(s.is_editing_message());
                assert_eq!(s.chat_input.lines(), ["group original"]);
            }

            {
                let mut s = state.lock().await;
                s.begin_edit_message(
                    saved.id,
                    true,
                    "group edited".to_string(),
                    TabContent::GroupChat("g-edit".to_string()),
                );
            }
            let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
            assert!(!process_key_event(enter, &state, &swarm_cmd_tx, &render_tx).await);

            let loaded = p2p_app::groups::load_group_messages("g-edit", 10).expect("reload");
            assert_eq!(loaded.len(), 1);
            assert_eq!(loaded[0].content, "group edited");
            assert!(swarm_cmd_rx.try_recv().is_err(), "edit is local-only");

            let s = state.lock().await;
            assert!(!s.is_editing_message());
            assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
            assert_eq!(
                s.group_messages["g-edit"][0],
                "12:00 [TestUser] group edited (edited)"
            );
        });
    });
}

#[test]
#[serial]
fn test_edit_attachment_message_keeps_one_chip_and_a_clean_prefill() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let attachment = p2p_app::files::MessageAttachment {
                file_id: "abc123".to_string(),
                name: "notes.txt".to_string(),
                size: 5,
                mime: None,
            };
            let mut meta = saved_broadcast_meta();
            meta.attachment = Some(attachment.clone());
            let saved =
                p2p_app::save_message_with_meta("body", None, "test-net", false, None, meta)
                    .expect("save attached message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut state = sent_broadcast_state(saved.id);
            state.messages[0].text = format!(
                "12:00 [TestUser] {}",
                p2p_app::files::render_message_body("body", Some(&attachment))
            );
            let state = Arc::new(Mutex::new(state));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let ctrl_e = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
            assert!(!process_key_event(ctrl_e, &state, &swarm_cmd_tx, &render_tx).await);
            {
                let mut s = state.lock().await;
                assert!(
                    s.is_editing_message(),
                    "Ctrl+E should arm edit mode for a sent message"
                );
                // Reset explicitly: select/cut can be flaky on some textarea states.
                s.chat_input.select_all();
                s.chat_input.cut();
                s.chat_input = ratatui_textarea::TextArea::default();
                s.chat_input.insert_str("edited");
            }
            let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::empty());
            assert!(!process_key_event(enter, &state, &swarm_cmd_tx, &render_tx).await);

            let loaded = p2p_app::load_messages("test-net", 10).expect("reload");
            let edited = loaded
                .iter()
                .find(|m| m.id == saved.id)
                .expect("saved message present after edit");
            assert_eq!(edited.content, "edited");
            let s = state.lock().await;
            let chip = p2p_app::files::file_chip(&attachment);
            assert_eq!(
                s.messages[0].text.matches(&chip).count(),
                1,
                "the chip must not be duplicated in memory or on reload"
            );
            let expected = p2p_app::fmt::with_edited_marker(&p2p_app::files::render_message_body(
                "edited",
                Some(&attachment),
            ));
            assert_eq!(s.messages[0].text, format!("12:00 [TestUser] {expected}"));
        });
    });
}

#[test]
#[serial]
fn test_delete_confirmation_tombstones_group_row_and_removes_line() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::groups::save_outgoing_group_message(
                "g-del",
                "group delete me",
                p2p_app::groups::GroupMessageMeta {
                    sender_nickname: Some("TestUser".to_string()),
                    msg_id: Some("group-wire".to_string()),
                    sent_at: Some(p2p_app::current_timestamp()),
                    attachment: None,
                    reply_to: None,
                },
            )
            .expect("save group message");

            let mut s = test_app_state();
            let tab = s
                .dynamic_tabs
                .add_group_tab("g-del".to_string(), "Group".to_string());
            s.active_tab = tab;
            s.group_messages.insert(
                "g-del".to_string(),
                std::collections::VecDeque::from(["group delete me".to_string()]),
            );
            s.group_message_ids.insert(
                "g-del".to_string(),
                std::collections::VecDeque::from([Some("group-wire".to_string())]),
            );
            s.group_message_db_ids.insert(
                "g-del".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.group_message_device_ids.insert(
                "g-del".to_string(),
                std::collections::VecDeque::from([None]),
            );
            s.begin_delete_message(
                saved.id,
                true,
                "group delete me".into(),
                TabContent::GroupChat("g-del".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(confirm_key(), &state, &swarm_cmd_tx, &render_tx).await;

            assert!(
                p2p_app::groups::load_group_messages("g-del", 10)
                    .expect("reload")
                    .is_empty()
            );
            assert!(swarm_cmd_rx.try_recv().is_err());
            let s = state.lock().await;
            assert_eq!(s.group_messages["g-del"].len(), 0);
            assert_eq!(s.group_message_db_ids["g-del"].len(), 0);
            assert_eq!(s.group_message_device_ids["g-del"].len(), 0);
            assert!(s.delete_message_prompt.is_none());
        });
    });
}

#[test]
fn test_delete_confirmation_tombstones_dm_row_and_removes_line() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let saved = p2p_app::save_message_with_meta(
                "dm delete me",
                Some("peer-dm-del"),
                "test-net",
                true,
                Some("peer-dm-del"),
                saved_broadcast_meta(),
            )
            .expect("save dm message");
            p2p_app::messages::mark_message_sent(saved.id).expect("mark sent");

            let mut s = test_app_state();
            let tab = s.dynamic_tabs.add_dm_tab("peer-dm-del".to_string());
            s.active_tab = tab;
            s.dm_messages.insert(
                "peer-dm-del".to_string(),
                std::collections::VecDeque::from(["dm delete me".to_string()]),
            );
            s.dm_message_ids.insert(
                "peer-dm-del".to_string(),
                std::collections::VecDeque::from([Some("dm-wire".to_string())]),
            );
            s.dm_message_db_ids.insert(
                "peer-dm-del".to_string(),
                std::collections::VecDeque::from([Some(saved.id)]),
            );
            s.begin_delete_message(
                saved.id,
                false,
                "dm delete me".into(),
                TabContent::Direct("peer-dm-del".into()),
            );
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(confirm_key(), &state, &swarm_cmd_tx, &render_tx).await;

            assert!(
                p2p_app::mobile_node::load_dm_messages("peer-dm-del".to_string(), 10)
                    .expect("reload")
                    .is_empty(),
                "DM history loader must skip the tombstone"
            );
            assert!(swarm_cmd_rx.try_recv().is_err(), "delete is local-only");
            let s = state.lock().await;
            assert_eq!(s.dm_messages["peer-dm-del"].len(), 0);
            assert_eq!(s.dm_message_db_ids["peer-dm-del"].len(), 0);
            assert!(s.delete_message_prompt.is_none());
        });
    });
}

#[test]
#[serial]
fn test_delete_confirmation_failure_surfaces_popup_and_keeps_line() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let mut s = sent_broadcast_state(5);
            s.begin_delete_message(9999, false, "delete me".into(), TabContent::Chat);
            let state = Arc::new(Mutex::new(s));
            let (swarm_cmd_tx, _) = mpsc::channel(4);
            let (render_tx, _) = mpsc::channel(4);

            let _ = process_key_event(confirm_key(), &state, &swarm_cmd_tx, &render_tx).await;

            let s = state.lock().await;
            // Failed delete keeps the confirmation armed for retry.
            assert!(s.delete_message_prompt.is_some());
            assert_eq!(
                s.message_db_ids,
                std::collections::VecDeque::from([Some(5)])
            );
            assert_eq!(s.messages.len(), 1);
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|p| p.starts_with("Could not delete message:")),
                "DB failure must be surfaced: {:?}",
                s.popup
            );
        });
    });
}

// ── persisted network peers (Settings b/r/x) ─────────────────────────────

#[test]
fn test_settings_shortcut_begins_network_peer_prompts() {
    let mut state = test_app_state();

    handle_settings_shortcut('b', &mut state);
    assert!(state.is_adding_network_peer());
    assert_eq!(
        state.network_peer_kind,
        Some(p2p_app::network_config::NetworkPeerKind::Bootstrap)
    );
    state.cancel_add_network_peer();

    handle_settings_shortcut('r', &mut state);
    assert!(state.is_adding_network_peer());
    assert_eq!(
        state.network_peer_kind,
        Some(p2p_app::network_config::NetworkPeerKind::Relay)
    );
}

#[test]
fn test_settings_shortcut_x_without_a_selection_is_a_noop() {
    let mut state = test_app_state();
    handle_settings_shortcut('x', &mut state);
    assert_eq!(state.network_peers, Vec::new());
    assert!(state.popup.is_none());
}

#[test]
fn test_network_peer_submission_ignores_empty_input() {
    let mut state = test_app_state();
    state.begin_add_network_peer(p2p_app::network_config::NetworkPeerKind::Bootstrap);
    handle_add_network_peer_submission(&mut state);
    assert!(!state.is_adding_network_peer());
    assert_eq!(state.network_peers, Vec::new());
    assert!(state.popup.is_none());
}

#[test]
#[serial]
fn test_network_peer_submission_persists_and_removes() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut state = test_app_state();
    state.begin_add_network_peer(p2p_app::network_config::NetworkPeerKind::Bootstrap);
    state.chat_input.insert_str(" /ip4/1.2.3.4/tcp/4001 ");
    handle_add_network_peer_submission(&mut state);

    assert!(!state.is_adding_network_peer(), "prompt closes on submit");
    assert!(state.popup.is_none(), "valid input has no error popup");
    assert_eq!(state.network_peers.len(), 1);
    assert_eq!(state.network_peers[0].multiaddr, "/ip4/1.2.3.4/tcp/4001");
    assert_eq!(
        state.network_peer_selection, 0,
        "the saved row is highlighted"
    );
    assert_eq!(
        p2p_app::network_config::list_network_peers()
            .expect("list")
            .len(),
        1
    );

    remove_selected_network_peer(&mut state);
    assert_eq!(state.network_peers, Vec::new());
    assert_eq!(
        p2p_app::network_config::list_network_peers()
            .expect("list")
            .len(),
        0
    );

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_network_peer_submission_reports_validation_errors() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut state = test_app_state();
    state.begin_add_network_peer(p2p_app::network_config::NetworkPeerKind::Relay);
    // A relay needs a /p2p/<peer-id> suffix.
    state.chat_input.insert_str("/ip4/1.2.3.4/tcp/4001");
    handle_add_network_peer_submission(&mut state);

    assert!(
        state.is_adding_network_peer(),
        "a rejected address stays in the prompt so it can be corrected"
    );
    assert_eq!(
        state.chat_input.lines().join("\n"),
        "/ip4/1.2.3.4/tcp/4001",
        "the rejected text is preserved"
    );
    assert_eq!(state.network_peers, Vec::new(), "nothing persisted");
    assert_eq!(
        p2p_app::network_config::list_network_peers()
            .expect("list")
            .len(),
        0
    );
    let popup = state.popup.expect("validation popup");
    assert!(
        popup.contains("relay address needs a /p2p/<peer-id> suffix"),
        "got: {popup}"
    );

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

// ── persisted network peers: the add prompt owns printable keys ──────────

fn settings_tab_index(state: &AppState) -> usize {
    // Find Settings by content; it is a suffix tab but Shares sits after it.
    (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(idx),
                TabContent::Settings
            )
        })
        .unwrap_or(0)
}

fn shares_tab_index(state: &AppState) -> usize {
    (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(idx),
                TabContent::Shares
            )
        })
        .unwrap_or(0)
}

#[tokio::test]
async fn test_settings_add_prompt_owns_printable_keys() {
    let state = Arc::new(Mutex::new(test_app_state()));
    {
        let mut s = state.lock().await;
        s.active_tab = settings_tab_index(&s);
    }
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    // `b` opens the bootstrap prompt. Each handled key renders once, so the
    // single-slot render channel must be drained between presses or the
    // second `send` blocks forever.
    let key = KeyEvent::new(KeyCode::Char('b'), KeyModifiers::empty());
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;
    while render_rx.try_recv().is_ok() {}

    // A second `b` must be captured as text, not restart the prompt.
    let _ = process_key_event(key, &state, &swarm_cmd_tx, &render_tx).await;
    while render_rx.try_recv().is_ok() {}

    let s = state.lock().await;
    assert_eq!(
        s.network_peer_kind,
        Some(p2p_app::network_config::NetworkPeerKind::Bootstrap)
    );
    assert_eq!(s.chat_input.lines().join("\n"), "b");
}

// ── Ctrl+O open received attachment (Flutter parity) ───────────────────────

#[tokio::test]
async fn test_ctrl_o_without_attachment_shows_popup_and_does_not_type() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.popup.as_deref(),
        Some("No downloaded attachment in this conversation")
    );
    // The modifier must keep `o` out of the composer.
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_o_is_inert_on_non_chat_tabs() {
    let mut s = test_app_state();
    s.active_tab = 1; // the Contacts fixed tab (fixed order: Chat, Contacts, Groups)
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.popup.is_none());
}

// ── Direct-address invite (Ctrl+G generate, Ctrl+V accept) ───────────────

#[tokio::test]
#[serial]
async fn test_ctrl_g_on_settings_generates_direct_invite_notice() {
    p2p_app::db::reset_db_url();
    let mut session = KeySession::new(test_app_state());
    {
        let mut s = session.state.lock().await;
        s.active_tab = settings_tab_index(&s);
    }
    assert!(
        !session
            .press_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL))
            .await
    );
    let s = session.state.lock().await;
    let popup = s.popup.as_deref().unwrap_or("");
    assert!(
        popup.contains("invite") || popup.contains("Could not generate invite"),
        "Ctrl+G should report invite generation result, got: {popup:?}"
    );
    if popup.contains("Direct invite") {
        assert_eq!(
            s.pending_clipboard.len(),
            1,
            "successful invite generation should copy the invite to the clipboard"
        );
        assert!(
            !s.pending_clipboard[0].is_empty(),
            "clipboard should contain the invite payload"
        );
    } else {
        assert!(
            s.pending_clipboard.is_empty(),
            "failed invite generation should not copy anything"
        );
    }
}

#[tokio::test]
#[serial]
async fn test_ctrl_v_on_settings_opens_direct_invite_prompt() {
    p2p_app::db::reset_db_url();
    let mut session = KeySession::new(test_app_state());
    {
        let mut s = session.state.lock().await;
        s.active_tab = settings_tab_index(&s);
    }
    assert!(
        !session
            .press_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL))
            .await
    );
    let s = session.state.lock().await;
    assert!(s.is_accepting_direct_invite());
}

#[tokio::test]
#[serial]
async fn test_direct_invite_accept_reject_keeps_prompt_text() {
    p2p_app::db::reset_db_url();
    let mut session = KeySession::new(test_app_state());
    {
        let mut s = session.state.lock().await;
        s.begin_accept_direct_invite("not-a-valid-invite");
    }
    assert!(
        !session
            .press_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
            .await
    );
    let s = session.state.lock().await;
    assert!(
        s.is_accepting_direct_invite(),
        "invalid invite should keep the accept prompt open for correction"
    );
    assert_eq!(s.chat_input.lines().join("\n"), "not-a-valid-invite");
    let expected_err =
        p2p_app::direct_invite::accept("not-a-valid-invite").expect_err("fixture is invalid");
    assert_eq!(
        s.popup.as_deref(),
        Some(p2p_app::fmt::direct_invite_not_accepted_notice(&expected_err).as_str()),
        "invalid invite should surface the Rust-owned rejection notice"
    );
}

#[tokio::test]
#[serial]
async fn test_direct_invite_accept_esc_cancels_prompt() {
    p2p_app::db::reset_db_url();
    let mut session = KeySession::new(test_app_state());
    {
        let mut s = session.state.lock().await;
        s.begin_accept_direct_invite("garbage");
    }
    assert!(
        !session
            .press_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
            .await
    );
    let s = session.state.lock().await;
    assert!(!s.is_accepting_direct_invite());
    assert_eq!(s.chat_input.lines().join("\n"), "");
}

// ── Ctrl+G open a location's map (Flutter parity) ────────────────────────

fn location_line() -> (String, String) {
    let input = p2p_app::location::LocationShareInput {
        latitude: 52.52,
        longitude: 13.405,
        accuracy: 12.5,
        mode: "once".to_string(),
        duration_secs: None,
        sensor_interval_secs: 10,
        send_interval_secs: 60,
        motion_gate: true,
        session_id: "session-1".to_string(),
        sequence: 1,
        is_final: false,
    };
    let body = p2p_app::location::build_location_message(input).expect("canonical body");
    let url = p2p_app::location::location_message_url(&body).expect("canonical map url");
    (format!("12:00:00 [alice] {body}"), url)
}

#[test]
fn test_target_location_url_scans_backwards_without_a_cursor() {
    let (line, url) = location_line();
    let mut s = app_state_with_chat_messages(2);
    if let Some(newest) = s.messages.back_mut() {
        newest.text = "12:01:00 [alice] just chat".to_string();
    }
    if let Some(older) = s.messages.front_mut() {
        older.text = line;
    }
    assert_eq!(
        s.target_location_url(&TabContent::Chat).as_deref(),
        Some(url.as_str())
    );
}

#[test]
fn test_target_location_url_respects_an_explicit_cursor() {
    let (line, url) = location_line();
    let mut s = app_state_with_chat_messages(2);
    if let Some(newest) = s.messages.back_mut() {
        newest.text = line;
    }
    assert!(s.select_message(&TabContent::Chat, 0));
    assert_eq!(
        s.target_location_url(&TabContent::Chat),
        None,
        "the cursor picked a plain row: Ctrl+G must never open an unrelated map"
    );
    assert!(s.select_message(&TabContent::Chat, 1));
    assert_eq!(
        s.target_location_url(&TabContent::Chat).as_deref(),
        Some(url.as_str())
    );
}

#[tokio::test]
async fn test_ctrl_g_without_location_shows_popup_and_does_not_type() {
    let mut s = app_state_with_chat_messages(1);
    if let Some(newest) = s.messages.back_mut() {
        newest.text = "12:00:00 [alice] hello there".to_string();
    }
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.popup.as_deref(),
        Some("No location message to open in this conversation")
    );
    // The modifier must keep `g` out of the composer.
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_g_is_inert_on_non_chat_tabs() {
    let mut s = test_app_state();
    s.active_tab = 1; // Contacts; no transcript owned by this tab.
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(state.lock().await.popup.is_none());
}

// ── Ctrl+C copy newest message to clipboard (Flutter parity) ─────────────

#[tokio::test]
async fn test_ctrl_c_copies_newest_message_in_chat() {
    let state = Arc::new(Mutex::new(reply_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.pending_clipboard,
        vec!["12:00 [Alice] older line".to_string()]
    );
    // The modifier must keep `c` out of the composer.
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_c_copies_selected_message_when_cursor_is_armed() {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [Alice] first".to_string(),
        sender_peer_id: Some("peer-a".to_string()),
    });
    s.message_ids.push_back(Some("id-1".to_string()));
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:01 [Bob] second".to_string(),
        sender_peer_id: Some("peer-b".to_string()),
    });
    s.message_ids.push_back(Some("id-2".to_string()));
    assert!(s.select_message(&TabContent::Chat, 0));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, vec!["12:00 [Alice] first".to_string()]);
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_c_copies_attachment_message_line() {
    let mut s = test_app_state();
    s.messages.push_back(p2p_app::DisplayMessage {
        text: "12:00 [Alice] [file] notes.txt (2 KiB)".to_string(),
        sender_peer_id: Some("peer-a".to_string()),
    });
    s.message_ids.push_back(Some("id-file".to_string()));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.pending_clipboard,
        vec!["12:00 [Alice] [file] notes.txt (2 KiB)".to_string()]
    );
}

#[tokio::test]
async fn test_ctrl_c_copies_selected_dm_message() {
    let mut s = test_app_state();
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    let dm = TabContent::Direct("peer-dm".to_string());
    s.dm_messages.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([
            "12:00 [Alice] hi".to_string(),
            "12:01 [Bob] yo".to_string(),
        ]),
    );
    s.dm_message_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some("id-1".to_string()), Some("id-2".to_string())]),
    );
    assert!(s.select_message(&dm, 0));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, vec!["12:00 [Alice] hi".to_string()]);
}

#[tokio::test]
async fn test_ctrl_c_copies_selected_group_message() {
    let mut s = test_app_state();
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    let group = TabContent::GroupChat("g-1".to_string());
    s.group_messages.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([
            "12:00 [Alice] hi".to_string(),
            "12:01 [Bob] yo".to_string(),
        ]),
    );
    s.group_message_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([Some("gid-1".to_string()), Some("gid-2".to_string())]),
    );
    assert!(s.select_message(&group, 1));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, vec!["12:01 [Bob] yo".to_string()]);
}

#[tokio::test]
async fn test_ctrl_c_copies_newest_dm_message_without_selection() {
    let mut s = test_app_state();
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    s.dm_messages.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([
            "12:00 [Alice] hi".to_string(),
            "12:01 [Bob] latest".to_string(),
        ]),
    );
    s.dm_message_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some("id-1".to_string()), Some("id-2".to_string())]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, vec!["12:01 [Bob] latest".to_string()]);
}

#[tokio::test]
async fn test_ctrl_c_on_empty_dm_does_not_queue_clipboard() {
    let mut s = test_app_state();
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, Vec::<String>::new());
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_c_copies_selected_edited_dm_message() {
    let mut s = test_app_state();
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    let dm = TabContent::Direct("peer-dm".to_string());
    s.dm_messages.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from(["12:00 [Alice] hello (edited)".to_string()]),
    );
    s.dm_message_ids.insert(
        "peer-dm".to_string(),
        std::collections::VecDeque::from([Some("id-1".to_string())]),
    );
    assert!(s.select_message(&dm, 0));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(
        s.pending_clipboard,
        vec!["12:00 [Alice] hello (edited)".to_string()]
    );
}

#[tokio::test]
async fn test_ctrl_c_on_empty_group_does_not_queue_clipboard() {
    let mut s = test_app_state();
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, Vec::<String>::new());
    assert_eq!(s.chat_input.lines().join(""), "");
}

#[tokio::test]
async fn test_ctrl_c_copies_newest_group_message_without_selection() {
    let mut s = test_app_state();
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    s.group_messages.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([
            "12:00 [Alice] hi".to_string(),
            "12:01 [Bob] latest".to_string(),
        ]),
    );
    s.group_message_ids.insert(
        "g-1".to_string(),
        std::collections::VecDeque::from([Some("gid-1".to_string()), Some("gid-2".to_string())]),
    );
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    assert_eq!(s.pending_clipboard, vec!["12:01 [Bob] latest".to_string()]);
}

#[tokio::test]
async fn test_ctrl_c_without_messages_queues_nothing() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert_eq!(state.lock().await.pending_clipboard, Vec::<String>::new());
}

#[tokio::test]
async fn test_ctrl_c_is_inert_on_settings_tab() {
    let mut s = test_app_state();
    // No dynamic tabs: Chat=0, Contacts=1, Groups=2, Log=3, Settings=4.
    s.active_tab = 4;
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Settings
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert_eq!(state.lock().await.pending_clipboard, Vec::<String>::new());
}

#[tokio::test]
#[serial]
async fn test_ctrl_c_copies_all_logs_on_log_tab() {
    p2p_app::init_logging();
    // `test_app_state` provisions a DB identity, which itself logs two lines —
    // construct it first, then clear so the snapshot is deterministic.
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("first log line");
    p2p_app::p2plog_error("second log line");

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    // The pure helper owns the exact join semantics; here we only need to see
    // that dispatch captured the whole buffer. `contains` keeps this robust
    // against unrelated tests appending to the global log buffer.
    let pending = &state.lock().await.pending_clipboard;
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert!(pending[0].contains("first log line"), "{pending:?}");
    assert!(pending[0].contains("second log line"), "{pending:?}");
    assert!(
        pending[0].contains('\n'),
        "lines must be joined: {pending:?}"
    );
}

#[tokio::test]
#[serial]
async fn test_ctrl_c_with_empty_logs_queues_nothing() {
    p2p_app::init_logging();
    // As above: construct state before clearing, so provisioning logs cannot
    // race into the snapshot the handler reads.
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();

    s.active_tab = 3; // Log
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert_eq!(state.lock().await.pending_clipboard, Vec::<String>::new());
}

#[tokio::test]
#[serial]
async fn test_c_clears_logs_on_log_tab() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("line to clear");

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    s.log_scroll_offset = 5;
    s.auto_scroll.log = false;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(
        !logs.iter().any(|l| l.contains("line to clear")),
        "logs should be cleared: {logs:?}"
    );
    let st = state.lock().await;
    assert_eq!(st.log_scroll_offset, 0);
    assert!(st.auto_scroll.log);
}

#[tokio::test]
#[serial]
async fn test_log_tab_copy_then_clear_flow() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("first flow line");
    p2p_app::p2plog_error("second flow line");

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    s.log_scroll_offset = 4;
    s.auto_scroll.log = false;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let pending = state.lock().await.pending_clipboard.clone();
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert!(pending[0].contains("first flow line"), "{pending:?}");
    assert!(pending[0].contains("second flow line"), "{pending:?}");
    assert_eq!(
        state.lock().await.popup.as_deref(),
        Some(p2p_app::fmt::logs_copied_notice())
    );

    // The copy confirmation is the active popup layer; Esc dismisses only it,
    // so the following bare `c` reaches the Log-tab clear shortcut.
    let exited = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    assert!(state.lock().await.popup.is_none());

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(
        !logs.iter().any(|l| l.contains("first flow line")),
        "logs should be cleared: {logs:?}"
    );
    let st = state.lock().await;
    assert_eq!(st.log_scroll_offset, 0);
    assert!(st.auto_scroll.log);
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_c_on_groups_tab_does_not_clear_logs() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("keep me");
    s.active_tab = 2; // Groups (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Groups
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(logs.iter().any(|l| l.contains("keep me")), "{logs:?}");
    let st = state.lock().await;
    assert_eq!(st.chat_input.lines().join(""), "");
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_c_on_group_tab_types_input_and_does_not_clear_logs() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("keep me");
    let group_tab = s
        .dynamic_tabs
        .add_group_tab("g-1".to_string(), "Group".to_string());
    s.active_tab = group_tab;
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::GroupChat(_)
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(logs.iter().any(|l| l.contains("keep me")), "{logs:?}");
    let st = state.lock().await;
    assert_eq!(st.chat_input.lines().join(""), "c");
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_c_on_dm_tab_types_input_and_does_not_clear_logs() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("keep me");
    s.dynamic_tabs.add_dm_tab("peer-dm".to_string());
    s.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT;
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Direct(_)
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(logs.iter().any(|l| l.contains("keep me")), "{logs:?}");
    let st = state.lock().await;
    assert_eq!(st.chat_input.lines().join(""), "c");
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_c_on_chat_tab_types_input_and_does_not_clear_logs() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("keep me");
    s.active_tab = 0; // Chat
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Chat
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let logs = p2p_app::get_tui_logs();
    assert!(logs.iter().any(|l| l.contains("keep me")), "{logs:?}");
    let st = state.lock().await;
    assert_eq!(st.chat_input.lines().join(""), "c");
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_ctrl_c_on_empty_log_tab_does_not_queue_clipboard() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let st = state.lock().await;
    assert!(
        st.pending_clipboard.is_empty(),
        "no logs means nothing to copy: {:?}",
        st.pending_clipboard
    );
    assert_eq!(
        st.popup.as_deref(),
        Some(p2p_app::fmt::logs_nothing_to_copy_notice())
    );
}

#[tokio::test]
#[serial]
async fn test_ctrl_c_on_log_tab_copies_logs_and_shows_notice() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();
    p2p_app::p2plog_info("log line for copy");

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let st = state.lock().await;
    assert_eq!(st.pending_clipboard.len(), 1);
    assert!(st.pending_clipboard[0].contains("log line for copy"));
    assert_eq!(
        st.popup.as_deref(),
        Some(p2p_app::fmt::logs_copied_notice())
    );
    drop(st);
    p2p_app::clear_tui_logs();
}

#[tokio::test]
#[serial]
async fn test_c_clears_logs_on_log_tab_when_already_empty() {
    p2p_app::init_logging();
    let mut s = test_app_state();
    p2p_app::clear_tui_logs();

    s.active_tab = 3; // Log (no dynamic tabs)
    assert!(matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        TabContent::Log
    ));
    s.log_scroll_offset = 3;
    s.auto_scroll.log = false;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    assert_eq!(p2p_app::get_tui_logs(), Vec::<String>::new());
    let st = state.lock().await;
    assert_eq!(st.log_scroll_offset, 0);
    assert!(st.auto_scroll.log);
}

// ── Reaction editor (US-008) ────────────────────────────────────────────
//
// These drive the real interactive key path (`process_key_event`), mirroring
// the Flutter widget tests for the same user story: Ctrl+Y opens the shared
// editor on the newest message, Enter validates + persists + refreshes chips,
// Esc cancels, and invalid tokens are rejected without touching stored data.

/// Point the active tab at the DM tab the helper created, so key dispatch
/// resolves the transcript (and its wire ids) the reaction editor reads.
fn focus_dm_tab(state: &mut AppState) {
    let idx = (0..state.dynamic_tabs.total_tab_count())
        .find(|&i| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(i),
                TabContent::Direct(_)
            )
        })
        .expect("helper created a DM tab");
    state.active_tab = idx;
}

#[tokio::test]
async fn test_ctrl_y_opens_reaction_editor_on_newest_message() {
    let mut state = app_state_with_dm_messages("react-peer", 3);
    focus_dm_tab(&mut state);
    let state = Arc::new(Mutex::new(state));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let exited = process_key_event(
        KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(!exited);

    let s = state.lock().await;
    assert!(s.is_adding_reaction(), "editor opened");
    assert_eq!(s.input_mode, p2p_app::InputMode::AddingReaction);
    assert_eq!(
        s.adding_reaction.as_ref().map(|p| p.msg_id.as_str()),
        Some("dm-2"),
        "targets the newest wire id in the DM transcript"
    );
    assert_eq!(s.chat_input.lines().join(""), "", "editor starts empty");
}

#[tokio::test]
async fn test_ctrl_y_without_a_message_shows_a_popup() {
    // The Chat tab of a fresh state has no transcript, so there is nothing to
    // react to; the shortcut must explain that instead of opening an editor.
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_adding_reaction());
    assert_eq!(
        s.popup.as_deref(),
        Some("No message to react to in this conversation")
    );
}

#[tokio::test]
async fn test_esc_cancels_the_reaction_editor() {
    let mut state = app_state_with_dm_messages("react-peer", 1);
    focus_dm_tab(&mut state);
    let state = Arc::new(Mutex::new(state));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let open = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
    let _ = process_key_event(open, &state, &swarm_cmd_tx, &render_tx).await;
    assert!(state.lock().await.is_adding_reaction(), "precondition");

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_adding_reaction(), "editor closed");
    assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
    assert_eq!(s.chat_input.lines().join(""), "");
    assert!(s.reactions.is_empty(), "cancelling stored nothing");
}

#[test]
#[serial]
fn test_enter_persists_reaction_and_refreshes_chips() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let local_peer = p2p_app::peers::local_peer_id_string().expect("local peer id");
    // Seed the wire message so reaction fan-out derives the DM partner from the
    // message's scope, exactly as a real received DM would be persisted.
    p2p_app::messages::save_message_with_meta(
        "hello",
        Some("react-peer"),
        "dm",
        true,
        None,
        p2p_app::messages::MessageMeta {
            msg_id: Some("dm-0".to_string()),
            ..Default::default()
        },
    )
    .expect("seed dm message");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = app_state_with_dm_messages("react-peer", 1);
        focus_dm_tab(&mut state);
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _render_rx) = mpsc::channel(4);

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
        // Whitespace around a pasted token is trimmed by the canonical rule.
        state.lock().await.chat_input.insert_str("  🚀  ");
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        // The network half: a `SendReaction` must fan out to the DM partner
        // with the trimmed token and this install's peer id, not a broadcast.
        let cmd = tokio::time::timeout(std::time::Duration::from_millis(100), swarm_cmd_rx.recv())
            .await
            .expect("timeout")
            .expect("expected SendReaction");
        match cmd {
            SwarmCommand::SendReaction { peer_ids, signal } => {
                assert_eq!(peer_ids, vec!["react-peer".to_string()]);
                assert_eq!(signal.msg_id, "dm-0");
                assert_eq!(signal.emoji, "🚀");
                assert_eq!(signal.actor, local_peer);
                assert!(!signal.remove, "first reaction is an add");
            }
            _ => panic!("expected SendReaction"),
        }

        let s = state.lock().await;
        assert!(!s.is_adding_reaction(), "editor consumed on success");
        assert_eq!(s.input_mode, p2p_app::InputMode::Chat);
        assert!(s.popup.is_none(), "unexpected popup: {:?}", s.popup);
        assert!(
            p2p_app::reactions::has_reaction("dm-0", &local_peer, "🚀").expect("has_reaction"),
            "reaction persisted under the trimmed token"
        );
        let chips = s.reactions.get("dm-0").expect("chips refreshed");
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].emoji, "🚀");
        assert_eq!(chips[0].count, 1);
        assert!(chips[0].mine, "own reaction is marked mine");
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_quick_reaction_digits_apply_the_rust_palette() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let local_peer = p2p_app::peers::local_peer_id_string().expect("local peer id");
    p2p_app::messages::save_message_with_meta(
        "hello",
        Some("react-peer"),
        "dm",
        true,
        None,
        p2p_app::messages::MessageMeta {
            msg_id: Some("dm-0".to_string()),
            ..Default::default()
        },
    )
    .expect("seed dm message");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = app_state_with_dm_messages("react-peer", 1);
        focus_dm_tab(&mut state);
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _render_rx) = mpsc::channel(4);

        // Open the editor and use both ends of the palette without typing.
        for (digit, emoji) in [('1', "👍"), ('6', "😢")] {
            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;
            assert!(state.lock().await.is_adding_reaction(), "editor opened");

            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char(digit), KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let cmd =
                tokio::time::timeout(std::time::Duration::from_millis(100), swarm_cmd_rx.recv())
                    .await
                    .expect("timeout")
                    .expect("expected SendReaction");
            match cmd {
                SwarmCommand::SendReaction { peer_ids, signal } => {
                    assert_eq!(peer_ids, vec!["react-peer".to_string()]);
                    assert_eq!(signal.msg_id, "dm-0");
                    assert_eq!(signal.emoji, emoji);
                    assert_eq!(signal.actor, local_peer);
                    assert!(!signal.remove, "palette digit adds a new reaction");
                }
                _ => panic!("expected SendReaction"),
            }
            let s = state.lock().await;
            assert!(!s.is_adding_reaction(), "palette consumed the editor");
            assert_eq!(s.chat_input.lines().join(""), "", "digit was not typed");
        }

        assert!(
            p2p_app::reactions::has_reaction("dm-0", &local_peer, "👍").expect("has_reaction"),
            "first palette token persisted"
        );
        assert!(
            p2p_app::reactions::has_reaction("dm-0", &local_peer, "😢").expect("has_reaction"),
            "last palette token persisted"
        );
        let chips = state
            .lock()
            .await
            .reactions
            .get("dm-0")
            .expect("chips")
            .clone();
        assert_eq!(chips.len(), 2);
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_digit_outside_the_reaction_editor_types_normally() {
    let mut state = app_state_with_dm_messages("react-peer", 1);
    focus_dm_tab(&mut state);
    let state = Arc::new(Mutex::new(state));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _render_rx) = mpsc::channel(4);

    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('1'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.chat_input.lines().join(""), "1");
    assert!(
        !s.is_adding_reaction(),
        "plain digits never open the editor"
    );
}

#[test]
#[serial]
fn test_reapplying_reaction_toggles_off_and_signals_remove() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let local_peer = p2p_app::peers::local_peer_id_string().expect("local peer id");
    p2p_app::messages::save_message_with_meta(
        "hello",
        Some("react-peer"),
        "dm",
        true,
        None,
        p2p_app::messages::MessageMeta {
            msg_id: Some("dm-0".to_string()),
            ..Default::default()
        },
    )
    .expect("seed dm message");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = app_state_with_dm_messages("react-peer", 1);
        focus_dm_tab(&mut state);
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _render_rx) = mpsc::channel(4);

        // Apply the same emoji twice through the real key path; the second
        // activation must toggle it off, not inflate the count.
        for expected_remove in [false, true] {
            let _ = process_key_event(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;
            state.lock().await.chat_input.insert_str("👍");
            let _ = process_key_event(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                &state,
                &swarm_cmd_tx,
                &render_tx,
            )
            .await;

            let cmd =
                tokio::time::timeout(std::time::Duration::from_millis(100), swarm_cmd_rx.recv())
                    .await
                    .expect("timeout")
                    .expect("expected SendReaction");
            match cmd {
                SwarmCommand::SendReaction { peer_ids, signal } => {
                    assert_eq!(peer_ids, vec!["react-peer".to_string()]);
                    assert_eq!(signal.emoji, "👍");
                    assert_eq!(signal.actor, local_peer);
                    assert_eq!(signal.remove, expected_remove);
                }
                _ => panic!("expected SendReaction"),
            }
        }

        let s = state.lock().await;
        assert!(
            !p2p_app::reactions::has_reaction("dm-0", &local_peer, "👍").expect("has_reaction"),
            "re-applying removed the reaction"
        );
        assert!(
            s.reactions.get("dm-0").is_none_or(Vec::is_empty),
            "chips refreshed to empty after toggle-off"
        );
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_enter_rejects_invalid_reaction_and_keeps_editor() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let local_peer = p2p_app::peers::local_peer_id_string().expect("local peer id");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = app_state_with_dm_messages("react-peer", 1);
        focus_dm_tab(&mut state);
        let state = Arc::new(Mutex::new(state));
        let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(4);
        let (render_tx, _render_rx) = mpsc::channel(4);

        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
        let too_long = "x".repeat(p2p_app::reactions::MAX_EMOJI_LEN + 1);
        state.lock().await.chat_input.insert_str(&too_long);
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;

        let s = state.lock().await;
        assert!(s.is_adding_reaction(), "editor stays open for correction");
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|p| p.starts_with("Invalid reaction:")),
            "validation error surfaced: {:?}",
            s.popup
        );
        assert!(s.reactions.is_empty(), "nothing stored on rejection");
        assert!(
            !p2p_app::reactions::has_reaction("dm-0", &local_peer, &too_long)
                .expect("has_reaction"),
            "invalid token never reached the database"
        );
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

// ── Realistic interactive sessions ──────────────────────────────────────
//
// Each test below drives one continuous arc through `KeySession`, which feeds
// `process_input_event` (the event loop's real entry point) and renders the
// resulting frame through the same renderer the terminal uses. These complement
// the focused key tests above by asserting that commands, DB rows, in-memory
// state and visible text still agree after a *sequence* of user actions.

const DM_SESSION_PEER: &str = "session-peer";
const DM_SESSION_ORIGINAL_ID: &str = "dm-original";

fn seed_dm_session_db() -> (TempDir, String) {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let local_peer = p2p_app::peers::local_peer_id_string().expect("local peer id");
    p2p_app::messages::save_message_with_meta(
        "hello from Alice",
        Some(DM_SESSION_PEER),
        "test-net",
        true,
        Some(&local_peer),
        p2p_app::messages::MessageMeta {
            msg_id: Some(DM_SESSION_ORIGINAL_ID.to_string()),
            ..Default::default()
        },
    )
    .expect("seed incoming DM");
    (dir, local_peer)
}

fn dm_session_state() -> AppState {
    let mut state = app_state_with_dm_messages(DM_SESSION_PEER, 0);
    state.dm_messages.insert(
        DM_SESSION_PEER.to_string(),
        std::collections::VecDeque::from(vec!["12:00 [Alice] hello from Alice".to_string()]),
    );
    state.dm_message_ids.insert(
        DM_SESSION_PEER.to_string(),
        std::collections::VecDeque::from(vec![Some(DM_SESSION_ORIGINAL_ID.to_string())]),
    );
    state.dm_message_db_ids.insert(
        DM_SESSION_PEER.to_string(),
        std::collections::VecDeque::from(vec![None]),
    );
    focus_dm_tab(&mut state);
    state
}

/// Ctrl+R → type → Enter: assert the captured quote, the outbound command, the
/// persisted row and the rendered transcript before later actions build on it.
async fn session_reply_and_send(session: &mut KeySession) -> (i32, String) {
    assert!(!session.press_ctrl_char('r').await);
    let tab = TabContent::Direct(DM_SESSION_PEER.to_string());
    let reply = {
        let s = session.state.lock().await;
        s.reply_draft(&tab).cloned().expect("reply draft")
    };
    assert_eq!(reply.msg_id, DM_SESSION_ORIGINAL_ID);
    assert_eq!(reply.sender, "Alice");
    assert_eq!(reply.preview, "hello from Alice");
    let reply_frame = session.frame_text().await;
    assert!(
        reply_frame.contains("Alice: hello from Alice"),
        "reply preview missing: {reply_frame}"
    );

    assert!(!session.type_text("reply body").await);
    assert!(!session.press_code(KeyCode::Enter).await);
    let commands = session.drain_commands();
    let (content, sent_reply, peer_id) = commands
        .iter()
        .find_map(|cmd| {
            if let SwarmCommand::SendDm {
                content,
                reply_to: Some(reply),
                peer_id,
                ..
            } = cmd
            {
                Some((content.clone(), reply.clone(), peer_id.clone()))
            } else {
                None
            }
        })
        .expect("SendDm carrying the reply snapshot");
    assert_eq!(content, "reply body");
    assert_eq!(peer_id, DM_SESSION_PEER);
    assert_eq!(sent_reply.msg_id, DM_SESSION_ORIGINAL_ID);
    assert_eq!(sent_reply.sender, "Alice");
    assert!(commands.iter().any(|cmd| matches!(
        cmd,
        SwarmCommand::SendTyping {
            is_typing: false,
            ..
        }
    )));

    let (db_id, sent_msg_id, line) = {
        let s = session.state.lock().await;
        let msgs = s.dm_messages.get(DM_SESSION_PEER).expect("dm transcript");
        let db_id = s
            .dm_message_db_ids
            .get(DM_SESSION_PEER)
            .and_then(std::collections::VecDeque::back)
            .and_then(|slot| *slot)
            .expect("sent row id");
        let sent_msg_id = s
            .dm_message_ids
            .get(DM_SESSION_PEER)
            .and_then(std::collections::VecDeque::back)
            .and_then(std::clone::Clone::clone)
            .expect("sent wire id");
        (db_id, sent_msg_id, msgs.back().cloned().expect("sent line"))
    };
    assert!(line.contains("↳ Alice: hello from Alice"));
    assert!(line.contains("reply body"));
    let reply_consumed = {
        let s = session.state.lock().await;
        s.reply_draft(&tab).is_none()
    };
    assert!(reply_consumed, "sending consumes the reply draft");

    let rows = p2p_app::messages::load_direct_messages(DM_SESSION_PEER, 20).expect("load DMs");
    let row = rows.iter().find(|row| row.id == db_id).expect("sent row");
    assert_eq!(row.content, "reply body");
    let stored = row
        .reply_to_json
        .as_deref()
        .and_then(p2p_app::reply::decode)
        .expect("stored reply snapshot");
    assert_eq!(stored.msg_id, DM_SESSION_ORIGINAL_ID);
    (db_id, sent_msg_id)
}

/// Ctrl+Y → stale popup → quick `1`: the digit must dismiss the old hint *and*
/// commit the canonical palette token, exactly as a correcting keystroke does.
async fn session_quick_reaction(session: &mut KeySession, msg_id: &str, local_peer: &str) {
    assert!(!session.press_ctrl_char('y').await);
    {
        let mut s = session.state.lock().await;
        s.popup = Some("stale validation hint".to_string());
    }
    assert!(!session.press_char('1').await);

    let token = *p2p_app::reactions::QUICK_REACTIONS
        .first()
        .expect("quick palette is not empty");
    let (peer_ids, signal) = session
        .drain_commands()
        .into_iter()
        .find_map(|cmd| match cmd {
            SwarmCommand::SendReaction { peer_ids, signal } => Some((peer_ids, *signal)),
            _ => None,
        })
        .expect("SendReaction");
    assert_eq!(peer_ids, vec![DM_SESSION_PEER.to_string()]);
    assert_eq!(signal.msg_id, msg_id);
    assert_eq!(signal.emoji, token);
    assert_eq!(signal.actor, local_peer);
    assert!(!signal.remove, "first reaction is an add");

    let s = session.state.lock().await;
    assert!(s.popup.is_none(), "successful commit clears stale hints");
    assert!(!s.is_adding_reaction());
    assert!(
        p2p_app::reactions::has_reaction(msg_id, local_peer, token).expect("has_reaction"),
        "palette token persisted"
    );
    let chips = s.reactions.get(msg_id).expect("chips refreshed");
    assert_eq!(chips.len(), 1);
    assert_eq!(chips[0].emoji, token);
    assert!(chips[0].mine);
    drop(s);
    let frame = session.frame_text().await;
    assert!(
        frame.contains(token),
        "frame did not show reaction: {frame}"
    );
}

/// Ctrl+E → clear → invalid empty commit → corrected text → Enter → Delete → y.
/// The correction key crosses the popup boundary; the successful edit clears it.
async fn session_edit_then_delete(session: &mut KeySession, db_id: i32) {
    assert!(!session.press_ctrl_char('e').await);
    assert!(!session.press_ctrl_char('k').await);
    assert!(!session.press_code(KeyCode::Enter).await);
    {
        let s = session.state.lock().await;
        assert!(s.is_editing_message());
        assert_eq!(s.popup.as_deref(), Some("Message body cannot be empty"));
    }
    assert!(!session.type_text("edited reply body").await);
    assert!(!session.press_code(KeyCode::Enter).await);
    {
        let s = session.state.lock().await;
        assert!(!s.is_editing_message());
        assert!(
            s.popup.is_none(),
            "successful edit clears the validation hint"
        );
        let line = s
            .dm_messages
            .get(DM_SESSION_PEER)
            .and_then(std::collections::VecDeque::back)
            .expect("edited line");
        assert!(line.contains("edited reply body"));
        assert!(line.contains("(edited)"));
    }
    assert_eq!(
        p2p_app::messages::message_body(db_id).expect("read edited body"),
        Some("edited reply body".to_string())
    );
    assert!(session.frame_text().await.contains("edited reply body"));

    assert!(!session.press_code(KeyCode::Delete).await);
    {
        let s = session.state.lock().await;
        assert!(s.delete_message_prompt.is_some(), "delete prompt armed");
    }
    assert!(!session.press_char('y').await);
    {
        let s = session.state.lock().await;
        assert!(s.delete_message_prompt.is_none());
        assert_eq!(
            p2p_app::messages::message_body(db_id).expect("read tombstone"),
            None,
            "local deletion is a tombstone"
        );
        let msgs = s
            .dm_messages
            .get(DM_SESSION_PEER)
            .expect("transcript after deletion");
        assert_eq!(msgs.len(), 1, "only the incoming row remains");
        assert!(!msgs.iter().any(|line| line.contains("edited reply body")));
    }
    assert!(!session.frame_text().await.contains("edited reply body"));
}

#[test]
#[serial]
fn test_dm_session_reply_reaction_edit_delete_through_real_keys() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_dir, local_peer) = seed_dm_session_db();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut session = KeySession::new(dm_session_state());
        let (db_id, sent_msg_id) = session_reply_and_send(&mut session).await;
        session_quick_reaction(&mut session, &sent_msg_id, &local_peer).await;
        session_edit_then_delete(&mut session, db_id).await;
        assert_eq!(session.drain_commands().len(), 0);
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

fn seed_contacts_db() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");
    let no_addrs: [String; 0] = [];
    p2p_app::peers::save_peer("peer0", &no_addrs).expect("save peer0");
    p2p_app::peers::save_peer("peer1", &no_addrs).expect("save peer1");
    dir
}

/// `/` → type `peer1` → Enter → `i` → `n` → invalid nickname → Backspace × 9 →
/// valid nickname → Enter. The filter survives navigation and editing; only the
/// name changes in state, the database and the rendered Peer Info pane.
#[test]
#[serial]
fn test_contacts_search_peer_info_local_nickname_session() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = seed_contacts_db();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = app_state_with_peers(2);
        state.active_tab = 1; // Contacts
        let mut session = KeySession::new(state);

        assert!(!session.press_char('/').await);
        assert!(!session.type_text("peer1").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        let s = session.state.lock().await;
        assert_eq!(s.contact_search, "peer1");
        assert_eq!(s.contacts.len(), 1);
        assert_eq!(s.contacts_all.len(), 2);
        assert_eq!(s.contacts[0].contact_id, "peer1");
        drop(s);
        let peer1_label = p2p_app::get_peer_display_name_or_short("peer1");
        let filtered_frame = session.frame_text().await;
        assert!(
            filtered_frame.contains(&peer1_label),
            "filtered frame missing {peer1_label}: {filtered_frame}"
        );

        assert!(!session.press_char('i').await);
        let peer_info_tab = {
            let s = session.state.lock().await;
            s.dynamic_tabs.tab_index_to_content(s.active_tab)
        };
        assert!(
            matches!(&peer_info_tab, TabContent::PeerInfo(id) if id == "peer1"),
            "unexpected tab: {peer_info_tab:?}"
        );
        assert!(!session.press_char('n').await);
        assert!(!session.type_text("bad name!").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_editing_local_nickname());
            assert_eq!(
                s.popup.as_deref(),
                Some("Local nickname: letters, numbers or dashes (max 20 characters)")
            );
        }

        // The first Backspace dismisses the validation hint and still erases a
        // character; the remaining eight clear the editor for the correction.
        for _ in 0.."bad name!".chars().count() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.type_text("Alice-1").await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let s = session.state.lock().await;
        assert!(
            s.popup.is_none(),
            "successful commit clears the validation hint"
        );
        assert!(!s.is_editing_nickname());
        assert_eq!(
            s.local_nicknames.get("peer1").map(String::as_str),
            Some("Alice-1")
        );
        assert_eq!(
            s.contact_search, "peer1",
            "filter survives Peer Info editing"
        );
        assert_eq!(s.contacts.len(), 1);
        assert!(
            matches!(
                s.dynamic_tabs.tab_index_to_content(s.active_tab),
                TabContent::PeerInfo(ref id) if id == "peer1"
            ),
            "still on the same Peer Info tab"
        );
        drop(s);

        let peers = p2p_app::peers::load_peers().expect("load peers");
        let peer = peers
            .iter()
            .find(|peer| peer.peer_id == "peer1")
            .expect("peer1 row");
        assert_eq!(peer.peer_local_nickname.as_deref(), Some("Alice-1"));
        assert!(session.frame_text().await.contains("Alice-1"));
        assert_eq!(session.drain_commands().len(), 0);
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

// ── realistic Groups and Settings key sessions ─────────────────────────────

fn seed_group_session_db() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("group-session.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    dir
}

/// `g` → prompt owns navigation → invalid empty name → corrected name → Enter
/// → group message → `BackTab` to the list → `d`/`y` leave. Every step crosses the
/// real dispatch path and is checked against the DB and queued commands.
#[test]
#[serial]
fn test_group_create_message_leave_session_through_real_keys() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = seed_group_session_db();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = test_app_state();
        state.active_tab = p2p_app::tui_tabs::FIXED_TAB_COUNT - 1; // Groups
        let mut session = KeySession::new(state);

        assert!(!session.press_char('g').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_creating_group());
            assert!(matches!(
                s.dynamic_tabs.tab_index_to_content(s.active_tab),
                TabContent::Groups
            ));
        }
        let prompt_frame = session.frame_text().await;
        assert!(
            prompt_frame.contains("Create or Join Group"),
            "group prompt title missing: {prompt_frame}"
        );

        // A modal prompt owns navigation; cycling tabs here would strand it on
        // a tab with no visible input box. Ctrl+P must not open Peer Info.
        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(!session.press_code(KeyCode::Up).await);
        assert!(!session.press_ctrl_char('p').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_creating_group());
            assert_eq!(s.active_tab, p2p_app::tui_tabs::FIXED_TAB_COUNT - 1);
            assert_eq!(s.dynamic_tabs.peer_info_tab_count(), 0);
        }

        // Group names are validated in Rust: an all-whitespace draft must stay
        // in the prompt with a hint, and the first correction key both clears
        // the hint and edits the text.
        assert!(!session.type_text("   ").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_creating_group());
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.contains("group name must not be empty"))
            );
        }
        for _ in 0..3 {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.type_text("Team Rocket").await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let groups = p2p_app::groups::list_groups().expect("list groups");
        let group = groups
            .iter()
            .find(|group| group.display_name == "Team Rocket")
            .expect("created group row");
        let group_id = group.group_id.clone();
        let commands = session.drain_commands();
        assert!(commands.iter().any(|cmd| matches!(
            cmd,
            SwarmCommand::SubscribeGroup { group_id: id } if id == &group_id
        )));
        let s = session.state.lock().await;
        assert!(!s.is_creating_group());
        assert!(s.popup.is_none());
        assert!(matches!(
            s.dynamic_tabs.tab_index_to_content(s.active_tab),
            TabContent::GroupChat(ref id) if id == &group_id
        ));
        drop(s);
        let created_frame = session.frame_text().await;
        assert!(
            created_frame.contains("Team Rocket"),
            "new group tab missing from frame: {created_frame}"
        );

        assert!(!session.type_text("hello group").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        let commands = session.drain_commands();
        assert!(commands.iter().any(|cmd| matches!(
            cmd,
            SwarmCommand::PublishGroup { group_id: id, content, .. }
                if id == &group_id && content == "hello group"
        )));
        let rows = p2p_app::groups::load_group_messages(&group_id, 20).expect("load messages");
        assert!(
            rows.iter().any(|row| row.content == "hello group"),
            "group message persisted"
        );
        assert!(
            session.frame_text().await.contains("hello group"),
            "group message rendered"
        );

        // Leave is armed from the group list, not the chat composer.
        assert!(!session.press_code(KeyCode::BackTab).await);
        assert!(!session.press_char('d').await);
        {
            let s = session.state.lock().await;
            assert!(s.group_leave_prompt.is_some(), "leave prompt armed");
        }
        assert!(!session.press_char('y').await);
        {
            let s = session.state.lock().await;
            assert!(s.group_leave_prompt.is_none());
            assert_eq!(
                s.dynamic_tabs.group_tab_count(),
                0,
                "the left group's tab is closed"
            );
            assert!(matches!(
                s.dynamic_tabs.tab_index_to_content(s.active_tab),
                TabContent::Groups
            ));
        }
        assert!(
            p2p_app::groups::find_group(&group_id)
                .expect("lookup")
                .is_none(),
            "leave deletes the local group row"
        );
        let commands = session.drain_commands();
        assert_eq!(
            commands.len(),
            1,
            "leave should queue only the unsubscribe command: {commands:?}"
        );
        assert!(matches!(
            &commands[0],
            SwarmCommand::UnsubscribeGroup { group_id: id } if id == &group_id
        ));
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

fn seed_settings_session_db() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("settings-session.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    dir
}

/// `d` → multiaddr → Enter dials; `b` → invalid address → correction → Enter
/// persists; a second `b` adds another row and `Up`/`x` removes the highlighted
/// one. Prompts keep the keyboard and rejected text stays editable.
#[test]
#[serial]
fn test_settings_dial_and_network_peer_session_through_real_keys() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = seed_settings_session_db();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut state = test_app_state();
        state.active_tab = settings_tab_index(&state);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('d').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_dialing_peer());
        }
        assert!(
            session.frame_text().await.contains("Dial peer address"),
            "dial prompt title missing"
        );
        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(!session.press_code(KeyCode::Down).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_dialing_peer());
            assert_eq!(s.active_tab, settings_tab_index(&s));
        }
        assert!(!session.type_text("/ip4/127.0.0.1/tcp/1234").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        let commands = session.drain_commands();
        assert!(commands.iter().any(|cmd| matches!(
            cmd,
            SwarmCommand::Dial { address } if address == "/ip4/127.0.0.1/tcp/1234"
        )));
        {
            let s = session.state.lock().await;
            assert!(!s.is_dialing_peer());
        }

        assert!(!session.press_char('b').await);
        assert!(
            session
                .frame_text()
                .await
                .contains("Add bootstrap multiaddr"),
            "network peer prompt title missing"
        );
        assert!(!session.type_text("not-an-address").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(
                s.is_adding_network_peer(),
                "invalid address keeps the prompt open"
            );
            assert_eq!(s.chat_input.lines().join("\n"), "not-an-address");
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.starts_with("Network peer not saved:"))
            );
        }
        assert!(!session.press_code(KeyCode::Esc).await);
        {
            let s = session.state.lock().await;
            assert!(s.popup.is_none(), "first Esc dismisses only the popup");
            assert!(
                s.is_adding_network_peer(),
                "the prompt survives the validation popup"
            );
            assert_eq!(s.chat_input.lines().join("\n"), "not-an-address");
        }
        for _ in 0.."not-an-address".chars().count() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.type_text("/ip4/1.2.3.4/tcp/4001").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(!s.is_adding_network_peer());
            assert!(s.popup.is_none());
            assert_eq!(s.network_peers.len(), 1);
            assert_eq!(s.network_peer_selection, 0);
        }

        assert!(!session.press_char('b').await);
        assert!(!session.type_text("/ip4/5.6.7.8/tcp/4001").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.network_peers.len(), 2);
            assert_eq!(s.network_peer_selection, 1);
        }
        assert!(!session.press_code(KeyCode::Up).await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.network_peer_selection, 0, "Up moves the highlight");
        }
        assert!(!session.press_char('x').await);
        let stored = p2p_app::network_config::list_network_peers().expect("list peers");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].multiaddr, "/ip4/5.6.7.8/tcp/4001");
        let frame = session.frame_text().await;
        assert!(frame.contains("/ip4/5.6.7.8/tcp/4001"));
        assert!(!frame.contains("/ip4/1.2.3.4/tcp/4001"));
        assert_eq!(session.drain_commands().len(), 0);
    });
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

// ── real-key message selection sessions ────────────────────────────────────

/// DM transcript with aligned wire/DB ids so every targeted verb has a stable
/// anchor. No rows are seeded: the edit/delete helpers only arm their prompts
/// here, and fall back to the rendered line when no DB body exists.
fn selection_dm_state() -> AppState {
    let mut state = app_state_with_dm_messages("cursor-peer", 0);
    let peer = "cursor-peer";
    state.dm_messages.insert(
        peer.to_string(),
        std::collections::VecDeque::from(vec![
            "12:00 [Alice] oldest body".to_string(),
            "12:01 [Me] middle body".to_string(),
            "12:02 [Me] newest body".to_string(),
        ]),
    );
    state.dm_message_ids.insert(
        peer.to_string(),
        std::collections::VecDeque::from(vec![
            Some("oldest-wire".to_string()),
            Some("middle-wire".to_string()),
            Some("newest-wire".to_string()),
        ]),
    );
    state.dm_message_db_ids.insert(
        peer.to_string(),
        std::collections::VecDeque::from(vec![None, Some(11), Some(13)]),
    );
    state.dm_scroll_state.insert(peer.to_string(), (0, true));
    state.chat_area_height = 8;
    focus_dm_tab(&mut state);
    state
}

#[tokio::test]
async fn test_message_cursor_moves_clamps_and_highlights_through_real_keys() {
    let mut session = KeySession::new(selection_dm_state());
    let dm = TabContent::Direct("cursor-peer".to_string());

    // With no cursor the newest row is only the *fallback target*, never a
    // highlighted selection.
    {
        let s = session.state.lock().await;
        assert_eq!(s.message_selection_index(&dm), None);
        assert_eq!(
            s.target_message_line(&dm).as_deref(),
            Some("12:02 [Me] newest body")
        );
    }

    // Bare arrows scroll the hovered section but never arm a message.
    assert!(!session.press_code(KeyCode::Up).await);
    {
        let s = session.state.lock().await;
        assert_eq!(s.message_selection_index(&dm), None);
    }

    let ctrl_up = KeyEvent::new(KeyCode::Up, KeyModifiers::CONTROL);
    assert!(!session.press_key(ctrl_up).await);
    assert_eq!(
        session.state.lock().await.message_selection_index(&dm),
        Some(1)
    );
    assert!(!session.press_key(ctrl_up).await);
    assert_eq!(
        session.state.lock().await.message_selection_index(&dm),
        Some(0)
    );
    // Clamped at the oldest row: no wrap to the newest one.
    assert!(!session.press_key(ctrl_up).await);
    assert_eq!(
        session.state.lock().await.message_selection_index(&dm),
        Some(0)
    );

    let highlighted = session.frame_highlighted_lines().await;
    assert!(
        highlighted.iter().any(|line| line.contains("oldest body")),
        "the cursor row is not highlighted: {highlighted:?}"
    );
    assert!(
        highlighted.iter().all(|line| !line.contains("middle body")),
        "an unselected row inherited the highlight: {highlighted:?}"
    );

    let ctrl_down = KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL);
    for _ in 0..5 {
        assert!(!session.press_key(ctrl_down).await);
    }
    assert_eq!(
        session.state.lock().await.message_selection_index(&dm),
        Some(2)
    );
    let highlighted = session.frame_highlighted_lines().await;
    assert!(
        highlighted.iter().any(|line| line.contains("newest body")),
        "the clamped newest row is not highlighted: {highlighted:?}"
    );
    assert_eq!(session.drain_commands().len(), 0);
}

#[test]
#[serial]
fn test_targeted_verbs_use_the_selected_row_through_real_keys() {
    with_local_delete_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let mut session = KeySession::new(selection_dm_state());
            let dm = TabContent::Direct("cursor-peer".to_string());

            // Arm the middle (DB-backed) row. Every verb below must target it,
            // not the newest row that the pre-selection fallback would pick.
            assert!(
                !session
                    .press_key(KeyEvent::new(KeyCode::Up, KeyModifiers::CONTROL))
                    .await
            );
            assert_eq!(
                session.state.lock().await.message_selection_index(&dm),
                Some(1)
            );

            assert!(!session.press_ctrl_char('c').await);
            {
                let s = session.state.lock().await;
                assert_eq!(
                    s.pending_clipboard,
                    vec!["12:01 [Me] middle body".to_string()]
                );
                assert_eq!(
                    s.popup.as_deref(),
                    Some(p2p_app::fmt::message_copied_notice())
                );
            }

            // The copy confirmation is the active popup layer: Esc dismisses
            // only that layer, leaving the selected row targeted for Ctrl+R.
            assert!(!session.press_code(KeyCode::Esc).await);
            {
                let s = session.state.lock().await;
                assert!(s.popup.is_none());
                assert_eq!(s.message_selection_index(&dm), Some(1));
            }

            assert!(!session.press_ctrl_char('r').await);
            {
                let s = session.state.lock().await;
                let reply = s.reply_draft(&dm).expect("reply draft");
                assert_eq!(reply.msg_id, "middle-wire");
            }
            assert!(!session.press_code(KeyCode::Esc).await);
            {
                let s = session.state.lock().await;
                assert!(s.reply_draft(&dm).is_none());
                assert_eq!(s.message_selection_index(&dm), Some(1));
            }

            assert!(!session.press_ctrl_char('y').await);
            {
                let s = session.state.lock().await;
                assert_eq!(
                    s.adding_reaction.as_ref().map(|p| p.msg_id.as_str()),
                    Some("middle-wire")
                );
            }
            assert!(!session.press_code(KeyCode::Esc).await);

            assert!(!session.press_ctrl_char('e').await);
            {
                let s = session.state.lock().await;
                assert_eq!(
                    s.editing_message.as_ref().map(|p| p.message_id),
                    Some(11),
                    "the selected sent row is edited"
                );
            }
            assert!(!session.press_code(KeyCode::Esc).await);

            assert!(!session.press_code(KeyCode::Delete).await);
            {
                let s = session.state.lock().await;
                assert_eq!(
                    s.delete_message_prompt.as_ref().map(|p| p.message_id),
                    Some(11),
                    "the selected sent row is deleted"
                );
            }
            assert!(!session.press_code(KeyCode::Esc).await);

            assert!(!session.press_ctrl_char('o').await);
            {
                let s = session.state.lock().await;
                assert_eq!(
                    s.popup.as_deref(),
                    Some("No downloaded attachment in this conversation")
                );
            }
            assert!(!session.press_code(KeyCode::Esc).await);

            {
                let s = session.state.lock().await;
                assert_eq!(s.message_selection_index(&dm), Some(1));
                assert!(s.popup.is_none());
            }
            assert_eq!(session.drain_commands().len(), 0);
        });
    });
}

#[tokio::test]
async fn test_esc_unwinds_only_the_active_conversation_one_layer_at_a_time() {
    let mut state = selection_dm_state();
    state.messages.push_back(p2p_app::DisplayMessage {
        text: "12:03 [Alice] broadcast body".to_string(),
        sender_peer_id: Some("alice".to_string()),
    });
    state
        .message_ids
        .push_back(Some("broadcast-wire".to_string()));
    state.message_db_ids.push_back(None);
    let chat = TabContent::Chat;
    let dm = TabContent::Direct("cursor-peer".to_string());
    assert!(state.begin_reply(&chat).is_some());
    assert!(state.begin_reply(&dm).is_some());
    assert!(state.select_message(&dm, 0));
    let mut session = KeySession::new(state);

    assert!(!session.press_code(KeyCode::Esc).await);
    {
        let s = session.state.lock().await;
        assert!(s.reply_draft(&chat).is_some(), "other draft survives");
        assert!(s.reply_draft(&dm).is_none());
        assert_eq!(s.message_selection_index(&dm), Some(0));
    }
    assert!(!session.press_code(KeyCode::Esc).await);
    {
        let s = session.state.lock().await;
        assert!(s.reply_draft(&chat).is_some());
        assert_eq!(s.message_selection_index(&dm), None);
    }
    assert!(!session.press_code(KeyCode::Esc).await);
    {
        let s = session.state.lock().await;
        assert!(matches!(
            s.dynamic_tabs.tab_index_to_content(s.active_tab),
            TabContent::Chat
        ));
        assert!(s.reply_draft(&chat).is_some());
    }
    assert!(!session.press_code(KeyCode::Esc).await);
    assert!(session.state.lock().await.reply_draft(&chat).is_none());
    assert_eq!(session.drain_commands().len(), 0);
}

#[tokio::test]
async fn test_stale_rendered_selection_still_consumes_one_esc_layer() {
    let mut state = selection_dm_state();
    let dm = TabContent::Direct("cursor-peer".to_string());
    state.message_selection.insert(
        "dm:cursor-peer".to_string(),
        crate::tui::state::MessageSelection::Rendered {
            text: "12:00 [Alice] oldest body".to_string(),
            occurrence: 0,
            loaded_len: 99,
        },
    );
    assert_eq!(state.message_selection_index(&dm), None);
    let active = state.active_tab;
    let mut session = KeySession::new(state);

    assert!(!session.press_code(KeyCode::Esc).await);
    let s = session.state.lock().await;
    assert!(
        !s.message_selection.contains_key("dm:cursor-peer"),
        "the stale anchor is dropped"
    );
    assert_eq!(
        s.active_tab, active,
        "Esc stops here instead of leaving the tab"
    );
    assert_eq!(s.message_selection_index(&dm), None);
}

#[tokio::test]
async fn test_group_message_cursor_highlights_row_through_real_keys() {
    let mut state = test_app_state();
    let group_id = "g-selection";
    let group_tab = state
        .dynamic_tabs
        .add_group_tab(group_id.to_string(), "Group".to_string());
    state.active_tab = group_tab;
    state.group_messages.insert(
        group_id.to_string(),
        std::collections::VecDeque::from(vec![
            "12:00 [Alice] group oldest".to_string(),
            "12:01 [Me] group middle".to_string(),
            "12:02 [Me] group newest".to_string(),
        ]),
    );
    state.group_message_ids.insert(
        group_id.to_string(),
        std::collections::VecDeque::from(vec![
            Some("group-oldest".to_string()),
            Some("group-middle".to_string()),
            Some("group-newest".to_string()),
        ]),
    );
    state.group_message_db_ids.insert(
        group_id.to_string(),
        std::collections::VecDeque::from(vec![None, None, None]),
    );
    state
        .group_scroll_state
        .insert(group_id.to_string(), (0, true));
    state.chat_area_height = 8;
    let mut session = KeySession::new(state);
    let group = TabContent::GroupChat(group_id.to_string());

    assert!(
        !session
            .press_key(KeyEvent::new(KeyCode::Up, KeyModifiers::CONTROL))
            .await
    );
    assert_eq!(
        session.state.lock().await.message_selection_index(&group),
        Some(1)
    );
    let highlighted = session.frame_highlighted_lines().await;
    assert!(
        highlighted.iter().any(|line| line.contains("group middle")),
        "the group cursor row is not highlighted: {highlighted:?}"
    );
    assert!(
        highlighted
            .iter()
            .all(|line| !line.contains("group newest")),
        "an unselected group row inherited the highlight: {highlighted:?}"
    );
    assert_eq!(session.drain_commands().len(), 0);
}

// ── private-share grant editor (Flutter parity) ──────────────────────────

/// Set up one share in an isolated DB and land the real app on its Shares tab.
/// The returned `TempDir` must outlive every DB call in the test.
fn share_db_state(
    owner: &str,
    kind: p2p_app::shares::ShareKind,
    public_write: bool,
    grants: &[(&str, p2p_app::shares::ShareMode)],
) -> (TempDir, AppState, String) {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let share = p2p_app::shares::create_share("Docs", owner, kind, public_write, None)
        .expect("create share");
    for &(user_id, mode) in grants {
        p2p_app::shares::set_grant(&share.share_id, user_id, mode).expect("seed grant");
    }

    let mut state = test_app_state();
    state.active_tab = shares_tab_index(&state);
    state.own_user_id = Some("owner".to_string());
    state.reload_shares();
    (dir, state, share.share_id)
}

fn share_grant_db_state(
    kind: p2p_app::shares::ShareKind,
    grants: &[(&str, p2p_app::shares::ShareMode)],
) -> (TempDir, AppState, String) {
    share_db_state("owner", kind, false, grants)
}

/// One canonical manifest with two files, persisted through the share store and
/// reloaded into the app state. The returned `TempDir` must outlive the DB use.
fn share_manifest_db_state() -> (TempDir, AppState, String) {
    let (dir, mut state, share_id) =
        share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
    let manifest = p2p_app::shares::ShareManifest {
        share_id: share_id.clone(),
        name: "Docs".to_string(),
        revision: 1,
        entries: vec![
            p2p_app::shares::ShareEntry::new(
                "docs/a.md".to_string(),
                p2p_app::files::hash_bytes(b"a"),
                1,
                Some("text/plain".to_string()),
            ),
            p2p_app::shares::ShareEntry::new(
                "docs/b.md".to_string(),
                p2p_app::files::hash_bytes(b"b"),
                1,
                Some("text/plain".to_string()),
            ),
        ],
    };
    p2p_app::shares::save_manifest(&share_id, &manifest).expect("seed manifest");
    state.reload_shares();
    (dir, state, share_id)
}

/// An isolated DB with a provisioned owner and no shares, landed on the Shares
/// tab. The returned `TempDir` must outlive every DB call in the test.
fn empty_share_db_state() -> (TempDir, AppState) {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut state = test_app_state();
    state.active_tab = shares_tab_index(&state);
    state.own_user_id = Some("owner".to_string());
    state.reload_shares();
    (dir, state)
}

fn share_kind_and_write(share_id: &str) -> (p2p_app::shares::ShareKind, bool) {
    let share = p2p_app::shares::get_share(share_id)
        .expect("get share")
        .expect("present");
    (share.kind, share.public_write)
}

fn close_share_grant_db() {
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

fn grant_mode(share_id: &str, user_id: &str) -> Option<p2p_app::shares::ShareMode> {
    p2p_app::shares::list_grants(share_id)
        .expect("list grants")
        .into_iter()
        .find(|grant| grant.user_id == user_id)
        .map(|grant| grant.mode)
}

#[test]
#[serial]
fn test_share_grant_add_through_real_keys_persists_and_reloads() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_grant_db_state(p2p_app::shares::ShareKind::Private, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('a').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_editing_share_grant());
            assert_eq!(s.chat_input.lines().join("\n"), "");
            assert!(matches!(
                s.share_grant_prompt.as_ref().map(|prompt| &prompt.action),
                Some(crate::tui::state::ShareGrantAction::Add {
                    mode: p2p_app::shares::ShareMode::ReadOnly,
                })
            ));
        }
        assert!(
            session
                .frame_text()
                .await
                .contains("Add share grant (readonly)"),
            "the prompt title must show the default canonical mode"
        );

        assert!(!session.type_text("alice").await);
        assert!(!session.press_code(KeyCode::Tab).await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.chat_input.lines().join("\n"), "alice");
            assert!(matches!(
                s.share_grant_prompt.as_ref().map(|prompt| &prompt.action),
                Some(crate::tui::state::ShareGrantAction::Add {
                    mode: p2p_app::shares::ShareMode::ReadWrite,
                })
            ));
        }
        assert!(
            session
                .frame_text()
                .await
                .contains("Add share grant (readwrite)"),
            "Tab must toggle the mode in place"
        );

        assert!(!session.press_code(KeyCode::Enter).await);
        assert_eq!(
            grant_mode(&share_id, "alice"),
            Some(p2p_app::shares::ShareMode::ReadWrite)
        );
        {
            let s = session.state.lock().await;
            assert!(!s.is_editing_share_grant());
            assert!(s.share_grant_prompt.is_none());
            assert_eq!(s.chat_input.lines().join("\n"), "");
            assert_eq!(s.share_event_notice.as_deref(), Some("Grant set for alice"));
        }
        let frame = session.frame_text().await;
        assert!(frame.contains("alice (readwrite)"), "frame: {frame}");
        assert!(frame.contains("Grant set for alice"), "frame: {frame}");
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_grant_revoke_uses_highlighted_grant_not_typed_text() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_grant_db_state(
            p2p_app::shares::ShareKind::Private,
            &[
                ("alice", p2p_app::shares::ShareMode::ReadOnly),
                ("bob", p2p_app::shares::ShareMode::ReadWrite),
            ],
        );
        let mut session = KeySession::new(state);

        let ctrl_down = KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL);
        let ctrl_up = KeyEvent::new(KeyCode::Up, KeyModifiers::CONTROL);
        assert!(!session.press_key(ctrl_up).await);
        assert_eq!(session.state.lock().await.share_grant_selection, 0);
        assert!(!session.press_key(ctrl_down).await);
        assert!(!session.press_key(ctrl_down).await);
        let (target, other) = {
            let s = session.state.lock().await;
            assert_eq!(s.share_grant_selection, 1);
            let grants = s.selected_share_grants();
            let target = grants[1].user_id.clone();
            let other = grants[0].user_id.clone();
            (target, other)
        };
        assert!(
            session.frame_text().await.contains(&format!("> {target}")),
            "the grant cursor must be visible in the detail pane"
        );

        assert!(!session.press_char('x').await);
        {
            let s = session.state.lock().await;
            assert!(matches!(
                s.share_grant_prompt.as_ref().map(|prompt| &prompt.action),
                Some(crate::tui::state::ShareGrantAction::Revoke { user_id })
                    if user_id == &target
            ));
            assert_eq!(s.chat_input.lines().join("\n"), target);
        }

        // The prefilled id is a confirmation, not an editable target: even if a
        // stray key lands, the stored action still owns the DB write.
        assert!(!session.type_text("mallory").await);
        assert_eq!(
            session.state.lock().await.chat_input.lines().join("\n"),
            target
        );

        assert!(!session.press_code(KeyCode::Enter).await);
        assert_eq!(grant_mode(&share_id, &target), None);
        assert!(
            grant_mode(&share_id, &other).is_some(),
            "the other grant must survive"
        );
        let expected_notice = format!("Grant revoked for {target}");
        {
            let s = session.state.lock().await;
            assert!(!s.is_editing_share_grant());
            assert_eq!(s.share_grant_selection, 0, "cursor clamps after reload");
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some(expected_notice.as_str())
            );
        }
        let frame = session.frame_text().await;
        assert!(frame.contains(&expected_notice), "frame: {frame}");
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_grant_add_rejects_empty_user_id_without_writing() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_grant_db_state(p2p_app::shares::ShareKind::Private, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('a').await);
        assert!(!session.press_code(KeyCode::Enter).await);
        assert!(
            session.state.lock().await.is_editing_share_grant(),
            "a rejected id keeps the editor open for correction"
        );
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Enter a verified user ID")
        );
        assert_eq!(
            p2p_app::shares::list_grants(&share_id).expect("list"),
            Vec::new()
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_grant_actions_refuse_public_shares_and_missing_grants() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_grant_db_state(p2p_app::shares::ShareKind::Public, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('a').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Grants only apply to private shares")
        );
        assert!(!session.state.lock().await.is_editing_share_grant());

        // A key dismisses the popup before the next shortcut is dispatched.
        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(!session.press_char('x').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Grants only apply to private shares")
        );
        assert_eq!(
            p2p_app::shares::list_grants(&share_id).expect("list"),
            Vec::new()
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_grant_revoke_without_selected_grant_shows_hint() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_grant_db_state(p2p_app::shares::ShareKind::Private, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('x').await);
        assert!(!session.state.lock().await.is_editing_share_grant());
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("No grant selected to revoke")
        );
        assert_eq!(
            p2p_app::shares::list_grants(&share_id).expect("list"),
            Vec::new()
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_grant_editor_owns_tab_and_mouse_until_cancelled() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_grant_db_state(
            p2p_app::shares::ShareKind::Private,
            &[("alice", p2p_app::shares::ShareMode::ReadOnly)],
        );
        let mut session = KeySession::new(state);

        assert!(!session.press_char('a').await);
        let active_tab = session.state.lock().await.active_tab;
        assert!(!session.type_text("bob").await);

        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(
            !session
                .press_mouse(wheel_event(MouseEventKind::ScrollDown))
                .await
        );
        assert!(!session.press_mouse(left_click_event(1, 4)).await);

        let frame = session.frame_text().await;
        assert!(frame.contains("Add share grant"), "frame: {frame}");
        {
            let s = session.state.lock().await;
            assert_eq!(s.active_tab, active_tab, "Tab stayed in the prompt");
            assert!(s.is_editing_share_grant());
            assert_eq!(s.chat_input.lines().join("\n"), "bob");
            assert_eq!(s.share_selection, 0);
        }
        assert_eq!(session.drain_commands().len(), 0);

        assert!(!session.press_code(KeyCode::Esc).await);
        {
            let s = session.state.lock().await;
            assert!(!s.is_editing_share_grant());
            assert!(s.share_grant_prompt.is_none());
            assert_eq!(s.chat_input.lines().join("\n"), "");
        }
        assert_eq!(
            p2p_app::shares::list_grants(&share_id).expect("list"),
            vec![p2p_app::shares::ShareGrant {
                user_id: "alice".to_string(),
                mode: p2p_app::shares::ShareMode::ReadOnly,
            }],
            "Esc must leave the persisted grants untouched"
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_creation_through_real_keys_persists_and_selects() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('c').await);
        let active_tab = session.state.lock().await.active_tab;
        assert!(session.state.lock().await.is_creating_share());
        assert!(session.state.lock().await.is_modal_editor());
        assert_eq!(session.state.lock().await.chat_input.lines().join("\n"), "");
        let frame = session.frame_text().await;
        assert!(frame.contains("Create share (name)"), "frame: {frame}");
        assert!(
            frame.contains("c: create a private share"),
            "frame: {frame}"
        );

        // A modal prompt owns Tab, arrows and the wheel: none may move the
        // highlight or leave the Shares tab while a name is being typed.
        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(!session.press_code(KeyCode::Down).await);
        assert!(
            !session
                .press_mouse(wheel_event(MouseEventKind::ScrollDown))
                .await
        );
        {
            let s = session.state.lock().await;
            assert_eq!(s.active_tab, active_tab);
            assert!(s.is_creating_share());
        }
        assert!(!session.type_text("Roadmap").await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let shares = p2p_app::shares::list_shares().expect("list shares");
        assert_eq!(shares.len(), 1, "Enter must persist exactly one share");
        let share = &shares[0];
        assert_eq!(share.name, "Roadmap");
        assert_eq!(share.owner_user_id, "owner");
        assert_eq!(share.kind, p2p_app::shares::ShareKind::Private);
        assert!(!share.public_write);
        assert_eq!(share.local_root, None);

        {
            let s = session.state.lock().await;
            assert!(!s.is_creating_share());
            assert_eq!(s.chat_input.lines().join("\n"), "");
            assert_eq!(s.shares.len(), 1);
            assert_eq!(s.share_selection, 0);
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some("Share created: Roadmap")
            );
        }
        let frame = session.frame_text().await;
        assert!(frame.contains("Roadmap"), "frame: {frame}");
        assert!(frame.contains("Share created: Roadmap"), "frame: {frame}");
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_creation_validation_and_cancel_leave_store_untouched() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('c').await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(
                s.is_creating_share(),
                "a rejected name keeps the editor open for correction"
            );
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.starts_with("Could not create share:"))
            );
        }
        assert!(
            p2p_app::shares::list_shares()
                .expect("list shares")
                .is_empty(),
            "validation must happen before any DB write"
        );

        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(!session.type_text("   ").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_creating_share());
            assert_eq!(s.chat_input.lines().join("\n"), "   ");
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.starts_with("Could not create share:"))
            );
        }

        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(!session.press_code(KeyCode::Esc).await);
        {
            let s = session.state.lock().await;
            assert!(!s.is_creating_share());
            assert_eq!(s.chat_input.lines().join("\n"), "");
        }
        assert!(
            p2p_app::shares::list_shares()
                .expect("list shares")
                .is_empty(),
            "Esc must never create a share"
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_creation_requires_a_provisioned_owner() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state) = empty_share_db_state();
        state.own_user_id = None;
        let mut session = KeySession::new(state);

        assert!(!session.press_char('c').await);
        assert!(!session.type_text("Docs").await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_creating_share());
            assert_eq!(s.popup.as_deref(), Some("Local user is not provisioned"));
        }
        let shares = p2p_app::shares::list_shares().expect("list shares");
        assert_eq!(shares, Vec::new());
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_without_selected_share_shows_notice() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(
            !session
                .press_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT))
                .await
        );

        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some(p2p_app::fmt::no_share_selected_notice())
        );
        assert!(s.share_delete_prompt.is_none());
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_key_arms_confirmation_and_captures_the_share() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let mut session = KeySession::new(state);

        assert!(
            !session
                .press_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT))
                .await
        );
        let frame = session.frame_text().await;
        assert!(frame.contains("Delete share \"Docs\"?"), "frame: {frame}");
        assert!(
            frame.contains("Files in the bound folder"),
            "the confirmation must explain what deletion keeps: {frame}"
        );
        {
            let s = session.state.lock().await;
            let prompt = s.share_delete_prompt.as_ref().expect("prompt armed by D");
            assert_eq!(prompt.share_id, share_id);
            assert_eq!(prompt.name, "Docs");
            assert_eq!(s.shares.len(), 1, "arming deletes nothing");
        }
        assert!(
            p2p_app::shares::get_share(&share_id)
                .expect("lookup")
                .is_some(),
            "the DB row must survive until confirmation"
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_confirmation_removes_row_grants_and_reloads() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_db_state(
            "owner",
            p2p_app::shares::ShareKind::Private,
            false,
            &[("alice", p2p_app::shares::ShareMode::ReadOnly)],
        );
        let mut session = KeySession::new(state);

        assert!(!session.press_char('D').await);
        assert!(!session.press_code(KeyCode::Enter).await);

        assert!(
            p2p_app::shares::get_share(&share_id)
                .expect("lookup")
                .is_none(),
            "confirmation must delete the share row"
        );
        assert!(
            p2p_app::shares::list_grants(&share_id)
                .expect("list grants")
                .is_empty(),
            "grants are removed with the share"
        );
        {
            let s = session.state.lock().await;
            assert!(s.share_delete_prompt.is_none(), "prompt consumed");
            assert!(s.shares.is_empty(), "list reloaded from the store");
            assert_eq!(s.share_selection, 0);
            assert_eq!(s.share_event_notice.as_deref(), Some("Share deleted: Docs"));
        }
        let frame = session.frame_text().await;
        assert!(frame.contains("Share deleted: Docs"), "frame: {frame}");
        assert!(session.drain_commands().is_empty(), "deletion stays local");
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_failure_keeps_confirmation_for_retry() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('D').await);
        let db_path = dir.path().join("test.db");
        let moved_db_path = dir.path().join("test.db.saved");
        std::fs::rename(&db_path, &moved_db_path).expect("move database out of the way");
        std::fs::create_dir(&db_path).expect("make the DB path unavailable");

        assert!(!session.press_code(KeyCode::Enter).await);

        let s = session.state.lock().await;
        let prompt = s
            .share_delete_prompt
            .as_ref()
            .expect("failed delete keeps confirmation open");
        assert_eq!(prompt.share_id, share_id);
        assert_eq!(prompt.name, "Docs");
        assert!(
            s.popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Could not delete share")),
            "failure should be visible: {:?}",
            s.popup
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_cancel_and_esc_leave_the_store_untouched() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let shares_tab = shares_tab_index(&state);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('D').await);
        assert!(!session.press_char('n').await);
        assert!(
            p2p_app::shares::get_share(&share_id)
                .expect("lookup")
                .is_some(),
            "an unrelated key cancels without deleting"
        );
        assert!(!session.press_char('D').await);
        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(
            p2p_app::shares::get_share(&share_id)
                .expect("lookup")
                .is_some(),
            "Esc cancels without deleting"
        );
        {
            let s = session.state.lock().await;
            assert!(s.share_delete_prompt.is_none());
            assert_eq!(s.shares.len(), 1);
            assert_eq!(s.active_tab, shares_tab, "Esc only cancels the prompt");
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_delete_prompt_swallows_wheel_and_tab_click() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        state.begin_share_delete(share_id.clone(), "Docs".to_string());
        assert_mouse_is_inert(state, "Delete share \"Docs\"?", 1, |s| {
            let prompt = s
                .share_delete_prompt
                .as_ref()
                .expect("prompt still owns the screen");
            assert_eq!(prompt.share_id, share_id);
            assert_eq!(prompt.name, "Docs");
            assert_eq!(s.shares.len(), 1);
        })
        .await;
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_visibility_keys_persist_and_reload() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let mut session = KeySession::new(state);
        assert!(
            session
                .frame_text()
                .await
                .contains("Access: p: toggle visibility | w: toggle public writes")
        );

        assert!(!session.press_char('p').await);
        assert_eq!(
            share_kind_and_write(&share_id),
            (p2p_app::shares::ShareKind::Public, false)
        );
        {
            let s = session.state.lock().await;
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some("Share is public (public write: no)")
            );
        }
        let frame = session.frame_text().await;
        assert!(frame.contains("Kind: public"), "got: {frame:?}");
        assert!(frame.contains("Public write: no"), "got: {frame:?}");

        assert!(!session.press_char('w').await);
        assert_eq!(
            share_kind_and_write(&share_id),
            (p2p_app::shares::ShareKind::Public, true)
        );
        let frame = session.frame_text().await;
        assert!(frame.contains("Kind: public"), "got: {frame:?}");
        assert!(frame.contains("Public write: yes"), "got: {frame:?}");

        assert!(!session.press_char('p').await);
        assert_eq!(
            share_kind_and_write(&share_id),
            (p2p_app::shares::ShareKind::Private, false),
            "returning to private must clear anonymous writes"
        );
        let frame = session.frame_text().await;
        assert!(frame.contains("Kind: private"), "got: {frame:?}");
        assert!(frame.contains("Public write: no"), "got: {frame:?}");
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_visibility_keys_refuse_foreign_shares_and_private_writes() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_db_state(
            "peer-owner",
            p2p_app::shares::ShareKind::Private,
            false,
            &[],
        );
        let mut session = KeySession::new(state);
        assert!(!session.press_char('p').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Only the share owner can change visibility")
        );
        assert_eq!(
            share_kind_and_write(&share_id),
            (p2p_app::shares::ShareKind::Private, false)
        );

        let (_dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let mut session = KeySession::new(state);
        assert!(!session.press_char('w').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Only public shares can allow anonymous writes")
        );
        assert_eq!(
            share_kind_and_write(&share_id),
            (p2p_app::shares::ShareKind::Private, false)
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

// ── Shares network actions ────────────────────────────────────────────────

#[test]
#[serial]
fn test_share_network_keys_select_peer_and_queue_canonical_commands() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
        // Insertion order is deliberately the reverse of canonical order.
        state.connected.on_peer_connected("peer-b".to_string());
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        let frame = session.frame_text().await;
        assert!(frame.contains("Connected peers (2)"), "frame: {frame}");
        assert!(frame.contains("> peer-a"), "frame: {frame}");

        assert!(!session.press_code(KeyCode::Right).await);
        assert_eq!(
            session
                .state
                .lock()
                .await
                .selected_share_device_id()
                .as_deref(),
            Some("peer-b")
        );
        let frame = session.frame_text().await;
        assert!(frame.contains("> peer-b"), "frame: {frame}");

        assert!(!session.press_char('m').await);
        let commands = session.drain_commands();
        assert_eq!(commands.len(), 1);
        match &commands[0] {
            SwarmCommand::RequestShareManifest {
                peer_id,
                share_id: id,
            } => {
                assert_eq!(peer_id, "peer-b");
                assert_eq!(id, &share_id);
            }
            other => panic!("expected manifest request, got {other:?}"),
        }
        assert_eq!(
            session.state.lock().await.share_event_notice.as_deref(),
            Some("Manifest requested from peer-b")
        );

        assert!(!session.press_char('o').await);
        let commands = session.drain_commands();
        assert_eq!(commands.len(), 1);
        match &commands[0] {
            SwarmCommand::SendShareOffer { peer_ids, offer } => {
                assert_eq!(peer_ids, &vec!["peer-b".to_string()]);
                assert_eq!(offer.share_id, share_id);
                assert_eq!(offer.name, "Docs");
                assert_eq!(offer.owner_user_id.as_deref(), Some("owner"));
            }
            other => panic!("expected share offer, got {other:?}"),
        }
        assert_eq!(
            session.state.lock().await.share_event_notice.as_deref(),
            Some("Share re-advertised to peer-b")
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_network_actions_require_share_and_connected_peer() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
        state.connected.on_peer_connected("peer-a".to_string());
        state.shares.clear();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('m').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Select a share and a connected peer")
        );
        assert_eq!(session.drain_commands().len(), 0);
        assert!(!session.press_code(KeyCode::Esc).await);

        {
            let mut s = session.state.lock().await;
            s.reload_shares();
            s.connected.on_peer_disconnected("peer-a", 1.0);
        }
        assert!(!session.press_char('m').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Select a share and a connected peer")
        );
        assert_eq!(session.drain_commands().len(), 0);
        assert!(!session.press_code(KeyCode::Esc).await);

        p2p_app::shares::delete_share(&share_id).expect("delete share");
        session
            .state
            .lock()
            .await
            .connected
            .on_peer_connected("peer-a".to_string());
        assert!(!session.press_char('o').await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("Share no longer exists")
        );
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_network_keys_are_inert_while_grant_editor_is_open() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_grant_db_state(
            p2p_app::shares::ShareKind::Private,
            &[("alice", p2p_app::shares::ShareMode::ReadOnly)],
        );
        state.connected.on_peer_connected("peer-b".to_string());
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        assert!(!session.press_char('a').await);
        assert!(!session.press_code(KeyCode::Right).await);
        assert!(!session.press_char('m').await);
        assert!(!session.press_char('o').await);

        {
            let s = session.state.lock().await;
            assert!(s.is_editing_share_grant());
            assert_eq!(s.selected_share_device_id().as_deref(), Some("peer-a"));
            assert_eq!(s.chat_input.lines().join("\n"), "mo");
            assert_eq!(s.share_selection, 0);
        }
        assert_eq!(session.drain_commands().len(), 0);
        assert_eq!(
            p2p_app::shares::list_grants(&share_id)
                .expect("list grants")
                .len(),
            1,
            "modal keys must not touch the canonical store"
        );
    });
    close_share_grant_db();
}

// ── manifest deletion publishing (Flutter parity) ─────────────────────────

#[test]
#[serial]
fn test_share_manifest_deletion_publishes_canonical_revision_through_real_keys() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        // Reverse insertion order proves the bare peer cursor still comes from
        // the canonical sorted list and is independent of the manifest cursor.
        state.connected.on_peer_connected("peer-b".to_string());
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        let frame = session.frame_text().await;
        assert!(frame.contains("> [ ] docs/a.md"), "frame: {frame}");
        assert!(frame.contains("  [ ] docs/b.md"), "frame: {frame}");

        assert!(
            !session
                .press_key(KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL))
                .await
        );
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_manifest_selection, 1);
            assert_eq!(s.share_device_selection, 0);
        }
        assert!(!session.press_code(KeyCode::Right).await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_manifest_selection, 1);
            assert_eq!(s.selected_share_device_id().as_deref(), Some("peer-b"));
        }

        assert!(!session.press_char('d').await);
        let frame = session.frame_text().await;
        assert!(frame.contains("> [x] docs/b.md"), "frame: {frame}");
        assert_eq!(
            session.state.lock().await.share_deleted_paths.len(),
            1,
            "repeating d must toggle one path, not append it"
        );

        assert!(!session.press_ctrl_char('d').await);
        let commands = session.drain_commands();
        assert_eq!(commands.len(), 1, "commands: {commands:?}");
        match &commands[0] {
            SwarmCommand::PublishShareSnapshot {
                peer_id,
                base_revision,
                manifest,
            } => {
                assert_eq!(peer_id, "peer-b");
                assert_eq!(*base_revision, 1);
                assert_eq!(manifest.share_id, share_id);
                assert_eq!(manifest.name, "Docs");
                assert_eq!(manifest.revision, 2);
                assert_eq!(manifest.entries.len(), 1);
                assert_eq!(manifest.entries[0].path, "docs/a.md");
            }
            other => panic!("unexpected command: {other:?}"),
        }
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_deleted_paths.len(), 0);
            assert_eq!(s.share_manifest_selection, 0);
            assert_eq!(s.share_manifest_revision, Some(1));
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some("Deletion of 1 file submitted to peer-b")
            );
        }
        // Publishing only queues a snapshot; the canonical row still advances
        // when the owner accepts it over the share lane.
        let stored = p2p_app::shares::get_share(&share_id)
            .expect("get share")
            .expect("present");
        assert_eq!(stored.revision, 1);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_manifest_deletion_draft_resets_when_a_new_revision_is_reloaded() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        assert!(
            !session
                .press_key(KeyEvent::new(KeyCode::Left, KeyModifiers::CONTROL))
                .await
        );
        assert!(!session.press_char('d').await);
        assert_eq!(session.state.lock().await.share_deleted_paths.len(), 1);

        let mut newer = p2p_app::shares::load_manifest(&share_id).expect("manifest");
        newer.revision = 2;
        p2p_app::shares::save_manifest(&share_id, &newer).expect("new revision");

        assert!(!session.press_char('r').await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.share_deleted_paths.len(), 0);
            assert_eq!(s.share_manifest_selection, 0);
            assert_eq!(s.share_manifest_revision, Some(2));
        }

        assert!(!session.press_ctrl_char('d').await);
        assert_eq!(session.drain_commands().len(), 0);
        assert!(session.state.lock().await.popup.is_some());
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_manifest_deletion_refuses_publish_when_the_store_moved_after_the_view_loaded() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        // The cached view is still on revision 1, but the canonical store has
        // moved on. The rebuilt candidate would be revision 3, so base 1 can
        // never be valid and no command may reach the owner.
        assert!(!session.press_char('d').await);
        let mut newer = p2p_app::shares::load_manifest(&share_id).expect("manifest");
        newer.revision = 2;
        p2p_app::shares::save_manifest(&share_id, &newer).expect("new revision");

        assert!(!session.press_ctrl_char('d').await);
        assert_eq!(session.drain_commands().len(), 0);
        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some("Manifest changed in the store: reload it with r")
        );
        assert_eq!(s.share_deleted_paths.len(), 1, "the draft stays editable");
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_manifest_deletion_keys_are_inert_while_a_modal_prompt_is_open() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, _share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        assert!(!session.press_char('c').await);
        assert!(session.state.lock().await.is_creating_share());
        assert!(
            !session
                .press_key(KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL))
                .await
        );
        assert!(!session.press_char('d').await);
        assert!(!session.press_ctrl_char('d').await);

        {
            let s = session.state.lock().await;
            assert!(s.is_creating_share());
            assert_eq!(s.share_manifest_selection, 0);
            assert_eq!(s.share_deleted_paths.len(), 0);
            assert_eq!(s.selected_share_device_id().as_deref(), Some("peer-a"));
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_manifest_rename_prompt_publishes_a_rust_built_revision() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        // R opens the editor on the highlighted entry, prefilled and captured.
        assert!(!session.press_char('R').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_renaming_share_entry());
            assert!(s.is_modal_editor());
            assert_eq!(s.chat_input.lines().join("\n"), "docs/a.md");
            assert_eq!(
                s.share_prompt_target
                    .as_ref()
                    .and_then(|prompt| prompt.entry_path.as_deref()),
                Some("docs/a.md")
            );
        }

        // Esc closes the prompt without writing anything.
        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(!session.state.lock().await.is_renaming_share_entry());
        assert_eq!(session.drain_commands().len(), 0);

        // Reopen, replace the path and submit: Rust builds the next revision.
        assert!(!session.press_char('R').await);
        for _ in 0.."docs/a.md".len() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.type_text("docs/z.md").await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let commands = session.drain_commands();
        assert_eq!(commands.len(), 1);
        match &commands[0] {
            SwarmCommand::PublishShareSnapshot {
                peer_id,
                base_revision,
                manifest,
            } => {
                assert_eq!(peer_id, "peer-a");
                assert_eq!(*base_revision, 1);
                assert_eq!(
                    manifest
                        .entries
                        .iter()
                        .map(|entry| entry.path.as_str())
                        .collect::<Vec<_>>(),
                    ["docs/b.md", "docs/z.md"]
                );
            }
            other => panic!("unexpected command: {other:?}"),
        }
        {
            let s = session.state.lock().await;
            assert!(!s.is_renaming_share_entry());
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some("Renamed docs/a.md to docs/z.md; submitted to peer-a")
            );
        }
        assert!(p2p_app::shares::get_share(&share_id).is_ok());
    });
    close_share_grant_db();
}

#[tokio::test]
async fn test_share_manifest_rename_requires_selected_share() {
    let mut state = test_app_state();
    // `AppState::new` reloads shares from the process-global DB; this case is
    // specifically about having no selected share, so make that explicit
    // instead of depending on parallel tests' DB contents.
    state.shares.clear();
    state.share_selection = 0;
    state.active_tab = shares_tab_index(&state);
    let mut session = KeySession::new(state);
    assert!(!session.press_char('R').await);
    let s = session.state.lock().await;
    assert_eq!(s.popup.as_deref(), Some("No share selected"));
    assert!(!s.is_renaming_share_entry());
}

#[test]
fn test_share_manifest_rename_requires_selected_manifest_entry() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, _share_id) = share_manifest_db_state();
        state.share_manifest_selection = usize::MAX;
        let mut session = KeySession::new(state);
        assert!(!session.press_char('R').await);
        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some("Select a manifest file with Ctrl+Left/Right first")
        );
        assert!(!s.is_renaming_share_entry());
    });
    close_share_grant_db();
}

#[test]
fn test_share_manifest_rename_prompt_rejects_empty_path() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        assert!(!session.press_char('R').await);
        for _ in 0.."docs/a.md".len() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.press_code(KeyCode::Enter).await);

        assert_eq!(session.drain_commands().len(), 0);
        {
            let s = session.state.lock().await;
            assert!(s.is_renaming_share_entry());
            assert_eq!(s.popup.as_deref(), Some("Enter the new manifest path"));
        }
        let manifest = p2p_app::shares::load_manifest(&share_id).expect("manifest");
        assert_eq!(manifest.entries.len(), 2);
    });
    close_share_grant_db();
}

#[test]
fn test_share_manifest_rename_prompt_requires_selected_peer() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state, share_id) = share_manifest_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('R').await);
        assert!(!session.press_code(KeyCode::Enter).await);

        assert_eq!(session.drain_commands().len(), 0);
        {
            let s = session.state.lock().await;
            assert!(s.is_renaming_share_entry());
            assert_eq!(s.chat_input.lines().join("\n"), "docs/a.md");
            assert_eq!(
                s.popup.as_deref(),
                Some("Select a connected peer before renaming")
            );
        }
        let manifest = p2p_app::shares::load_manifest(&share_id).expect("manifest");
        assert_eq!(
            manifest
                .entries
                .iter()
                .map(|entry| entry.path.as_str())
                .collect::<Vec<_>>(),
            ["docs/a.md", "docs/b.md"]
        );
    });
    close_share_grant_db();
}

#[test]
fn test_share_manifest_rename_prompt_keeps_text_on_invalid_rename() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state, share_id) = share_manifest_db_state();
        state.connected.on_peer_connected("peer-a".to_string());
        let mut session = KeySession::new(state);

        assert!(!session.press_char('R').await);
        for _ in 0.."docs/a.md".len() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.type_text("docs/b.md").await);
        assert!(!session.press_code(KeyCode::Enter).await);

        assert_eq!(session.drain_commands().len(), 0);
        {
            let s = session.state.lock().await;
            assert!(s.is_renaming_share_entry());
            assert_eq!(s.chat_input.lines().join("\n"), "docs/b.md");
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|msg| msg.contains("Could not rename share file"))
            );
        }
        let manifest = p2p_app::shares::load_manifest(&share_id).expect("manifest");
        assert_eq!(
            manifest
                .entries
                .iter()
                .map(|entry| entry.path.as_str())
                .collect::<Vec<_>>(),
            ["docs/a.md", "docs/b.md"]
        );
    });
    close_share_grant_db();
}

// ── peer-share discovery (Flutter parity) ─────────────────────────────────

fn discovered_offer(share_id: &str, name: &str, revision: u64) -> p2p_app::shares::ShareOffer {
    p2p_app::shares::ShareOffer {
        share_id: share_id.to_string(),
        name: name.to_string(),
        kind: p2p_app::shares::ShareKind::Private,
        revision,
        public_write: false,
        owner_user_id: None,
    }
}

/// Canonical sorted connected peers plus three discovered offers, landed on the
/// Shares tab with independent cursors at their defaults.
fn discovered_offers_state() -> AppState {
    let mut state = test_app_state();
    state.active_tab = shares_tab_index(&state);
    // Reverse insertion order proves the network target comes from the sorted list.
    for peer in ["peer-c", "peer-a", "peer-b"] {
        state.connected.on_peer_connected(peer.to_string());
    }
    for (peer, id, name, rev) in [
        ("peer-a", "a", "Alpha", 1),
        ("peer-b", "b", "Bravo", 2),
        ("peer-c", "c", "Charlie", 3),
    ] {
        state.record_discovered_share(peer.to_string(), discovered_offer(id, name, rev));
    }
    state
}

#[tokio::test]
async fn test_share_discovery_f_sends_list_shares_to_canonical_selected_peer() {
    // `f` only queues a command; it never touches the DB, so no serial guard
    // or isolated database is needed here.
    let mut session = KeySession::new(discovered_offers_state());

    assert!(!session.press_char('f').await);
    let commands = session.drain_commands();
    assert_eq!(commands.len(), 1, "commands: {commands:?}");
    match &commands[0] {
        SwarmCommand::ListShares { peer_id } => assert_eq!(peer_id, "peer-a"),
        other => panic!("unexpected command: {other:?}"),
    }
    let s = session.state.lock().await;
    assert_eq!(
        s.share_event_notice.as_deref(),
        Some("Share discovery requested from peer-a")
    );
    assert_eq!(s.discovered_shares.len(), 3, "asking never mutates offers");
}

#[test]
fn test_share_discovery_retransmit_updates_row_without_duplication() {
    let mut state = discovered_offers_state();
    state.share_discovery_selection = 0;
    state.record_discovered_share("peer-a".to_string(), discovered_offer("a", "Alpha v2", 9));
    assert_eq!(state.discovered_shares.len(), 3);
    assert_eq!(state.discovered_shares[0].offer.name, "Alpha v2");
    assert_eq!(state.discovered_shares[0].offer.revision, 9);
    assert_eq!(
        state.share_discovery_selection, 0,
        "retransmit must keep selection on the same row key"
    );
}

#[tokio::test]
async fn test_share_discovery_f_without_peer_shows_hint_and_sends_nothing() {
    let mut state = test_app_state();
    state.active_tab = shares_tab_index(&state);
    let mut session = KeySession::new(state);

    assert!(!session.press_char('f').await);
    assert_eq!(session.drain_commands().len(), 0);
    assert_eq!(
        session.state.lock().await.popup.as_deref(),
        Some("Connect a peer before discovering shares")
    );
}

#[tokio::test]
async fn test_share_discovery_cursor_keys_move_only_the_offer_selection() {
    let mut session = KeySession::new(discovered_offers_state());

    let frame = session.frame_text().await;
    assert!(frame.contains("Discovered offers (3):"), "frame: {frame}");
    assert!(
        frame.contains("> Alpha [private] rev 1 from peer-a"),
        "frame: {frame}"
    );

    assert!(!session.press_char('j').await);
    assert_eq!(session.state.lock().await.share_discovery_selection, 1);
    assert!(!session.press_char('j').await);
    assert_eq!(session.state.lock().await.share_discovery_selection, 2);
    let frame = session.frame_text().await;
    assert!(
        frame.contains("> Charlie [private] rev 3 from peer-c"),
        "frame: {frame}"
    );

    assert!(!session.press_char('j').await);
    assert_eq!(
        session.state.lock().await.share_discovery_selection,
        2,
        "clamped"
    );
    assert!(!session.press_char('k').await);
    assert_eq!(session.state.lock().await.share_discovery_selection, 1);
    assert!(!session.press_char('k').await);
    assert_eq!(session.state.lock().await.share_discovery_selection, 0);
    assert!(!session.press_char('k').await);
    assert_eq!(
        session.state.lock().await.share_discovery_selection,
        0,
        "clamped"
    );

    {
        let s = session.state.lock().await;
        assert_eq!(s.share_selection, 0);
        assert_eq!(s.share_grant_selection, 0);
        assert_eq!(s.share_manifest_selection, 0);
        assert_eq!(s.share_device_selection, 0);
    }
    assert_eq!(session.drain_commands().len(), 0);
}

#[tokio::test]
async fn test_share_discovery_keys_are_inert_while_a_modal_editor_is_open() {
    let mut session = KeySession::new(discovered_offers_state());

    assert!(!session.press_char('c').await);
    assert!(session.state.lock().await.is_creating_share());
    assert!(!session.press_char('j').await);
    assert!(!session.press_char('f').await);
    assert!(!session.press_char('k').await);

    {
        let s = session.state.lock().await;
        assert!(s.is_creating_share());
        assert_eq!(s.share_discovery_selection, 0);
        assert_eq!(s.discovered_shares.len(), 3);
        assert_eq!(s.chat_input.lines().join("\n"), "jfk");
        assert!(s.share_event_notice.is_none());
    }
    assert_eq!(session.drain_commands().len(), 0);
}

#[test]
#[serial]
fn test_share_discovery_enter_accepts_offer_through_the_canonical_store() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, mut state) = empty_share_db_state();
        state.record_discovered_share(
            "peer-a".to_string(),
            discovered_offer("remote-1", "Remote docs", 3),
        );
        let mut session = KeySession::new(state);

        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.discovered_shares.is_empty(), "accepted offer is consumed");
            assert_eq!(s.shares.len(), 1);
            assert_eq!(s.shares[0].share_id, "remote-1");
            assert_eq!(s.share_selection, 0);
            assert_eq!(
                s.share_event_notice.as_deref(),
                Some("Added Remote docs from peer-a")
            );
        }
        let stored = p2p_app::shares::get_share("remote-1")
            .expect("get share")
            .expect("share stored canonically");
        assert_eq!(stored.name, "Remote docs");
        // A stub starts at revision 0: the advertised revision is untrusted
        // metadata, so the canonical store never adopts it.
        assert_eq!(stored.revision, 0);
        assert!(
            p2p_app::shares::is_unknown_owner_id(&stored.owner_user_id),
            "an unclaimed owner must never become a real account id"
        );
        // Accepting is a local store write; no network command is queued.
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_discovery_enter_without_offer_does_not_accept_any_share() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_code(KeyCode::Enter).await);
        assert_eq!(
            session.state.lock().await.popup.as_deref(),
            Some("No discovered share selected")
        );
        assert_eq!(session.drain_commands().len(), 0);
        assert_eq!(
            p2p_app::shares::list_shares().expect("list shares"),
            Vec::new()
        );
    });
    close_share_grant_db();
}

// ── local folder binding / snapshot / publishing (Flutter parity) ────────

#[test]
#[serial]
fn test_share_snapshot_without_selected_share_shows_notice() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('s').await);

        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some(p2p_app::fmt::no_share_selected_notice())
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_snapshot_without_bound_root_shows_notice() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, state, _share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('s').await);

        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some(p2p_app::fmt::share_bind_folder_required_notice())
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_bind_snapshot_and_publish_through_real_keys() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
        let root_dir = TempDir::new().expect("root dir");
        std::fs::write(root_dir.path().join("a.txt"), b"alpha").expect("write file");
        let root = root_dir.path().to_str().expect("root path");
        let canonical = root_dir
            .path()
            .canonicalize()
            .expect("canonical root")
            .to_string_lossy()
            .into_owned();
        state.connected.on_peer_connected("peer-a".to_string());
        state.clamp_share_device_selection(None);
        let mut session = KeySession::new(state);

        let frame = session.frame_text().await;
        for hint in [
            "b: bind folder",
            "A: add file",
            "R: rename",
            "s: snapshot",
            "u: publish",
        ] {
            assert!(frame.contains(hint), "missing {hint}; frame: {frame}");
        }

        assert!(!session.press_char('b').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_binding_share());
            assert!(s.is_modal_editor());
            assert_eq!(
                s.share_prompt_target
                    .as_ref()
                    .map(|prompt| prompt.share_id.as_str()),
                Some(share_id.as_str())
            );
        }
        let bind_frame = session.frame_text().await;
        assert!(
            bind_frame.contains("Bind folder for"),
            "frame: {bind_frame}"
        );

        // A modal prompt owns navigation keys and the wheel until it commits.
        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(!session.press_code(KeyCode::Down).await);
        assert!(
            !session
                .press_mouse(wheel_event(MouseEventKind::ScrollDown))
                .await
        );
        assert!(!session.type_text(root).await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let stored = p2p_app::shares::get_share(&share_id)
            .expect("get share")
            .expect("present");
        assert_eq!(stored.local_root.as_deref(), Some(canonical.as_str()));
        {
            let s = session.state.lock().await;
            assert!(!s.is_binding_share());
            assert!(s.share_prompt_target.is_none());
            assert!(
                s.share_event_notice
                    .as_deref()
                    .is_some_and(|notice| notice.starts_with("Folder bound for"))
            );
        }

        assert!(!session.press_char('s').await);
        let stored = p2p_app::shares::get_share(&share_id)
            .expect("get share")
            .expect("present");
        assert_eq!(stored.revision, 1);
        let manifest = stored.manifest.expect("manifest");
        assert_eq!(manifest.share_id, share_id);
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].path, "a.txt");

        assert!(!session.press_char('u').await);
        let commands = session.drain_commands();
        assert_eq!(commands.len(), 1, "one publish command per keypress");
        match commands.first().expect("publish command") {
            SwarmCommand::PublishShareSnapshot {
                peer_id,
                base_revision,
                manifest,
            } => {
                assert_eq!(peer_id, "peer-a");
                assert_eq!(*base_revision, 0, "the peer accepts base + 1");
                assert_eq!(manifest.revision, 1);
                assert_eq!(manifest.share_id, share_id);
                assert_eq!(manifest.entries.len(), 1);
            }
            other => panic!("unexpected swarm command: {other:?}"),
        }
        let frame = session.frame_text().await;
        assert!(
            frame.contains("Revision 1 submitted to peer-a"),
            "frame: {frame}"
        );

        // The prompt prefills the live binding; an emptied line clears it in the
        // same canonical store without deleting any manifest or blob.
        assert!(!session.press_char('b').await);
        assert_eq!(
            session.state.lock().await.chat_input.lines().join("\n"),
            canonical
        );
        for _ in 0..canonical.chars().count() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        assert!(!session.press_code(KeyCode::Enter).await);
        let cleared = p2p_app::shares::get_share(&share_id)
            .expect("get share")
            .expect("present");
        assert_eq!(cleared.local_root, None);
        assert_eq!(
            cleared.revision, 1,
            "clearing a binding must not re-version"
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_binding_keeps_captured_target_after_reload_and_rejects_bad_root() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, mut state, first_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let other = p2p_app::shares::create_share(
            "Other",
            "owner",
            p2p_app::shares::ShareKind::Private,
            false,
            None,
        )
        .expect("create other share");
        state.reload_shares();
        let first_index = state
            .shares
            .iter()
            .position(|share| share.share_id == first_id)
            .expect("first share");
        state.select_share(first_index);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('b').await);
        // Simulate a share event that reloads the store and moves the cursor
        // while the prompt is open: Enter must still write the captured share.
        {
            let mut s = session.state.lock().await;
            s.reload_shares();
            let other_index = s
                .shares
                .iter()
                .position(|share| share.share_id == other.share_id)
                .expect("other share");
            s.select_share(other_index);
        }

        let bad_root = "/definitely/not/a/folder";
        assert!(!session.type_text(bad_root).await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_binding_share());
            assert_eq!(
                s.share_prompt_target
                    .as_ref()
                    .map(|prompt| prompt.share_id.as_str()),
                Some(first_id.as_str())
            );
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.starts_with("Could not bind share folder:"))
            );
        }
        assert_eq!(
            p2p_app::shares::get_share(&first_id)
                .expect("get share")
                .expect("present")
                .local_root,
            None,
            "a rejected path must not write anything"
        );

        for _ in 0..bad_root.chars().count() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }
        let root_dir = TempDir::new().expect("root dir");
        let root = root_dir.path().to_str().expect("root path");
        let canonical = root_dir
            .path()
            .canonicalize()
            .expect("canonical root")
            .to_string_lossy()
            .into_owned();
        assert!(!session.type_text(root).await);
        assert!(!session.press_code(KeyCode::Enter).await);

        assert_eq!(
            p2p_app::shares::get_share(&first_id)
                .expect("get share")
                .expect("present")
                .local_root
                .as_deref(),
            Some(canonical.as_str())
        );
        assert_eq!(
            p2p_app::shares::get_share(&other.share_id)
                .expect("get share")
                .expect("present")
                .local_root,
            None,
            "the moved selection must never become the write target"
        );
        {
            let s = session.state.lock().await;
            assert!(!s.is_binding_share());
            assert_eq!(
                s.shares
                    .get(s.share_selection)
                    .map(|share| share.share_id.as_str()),
                Some(first_id.as_str()),
                "the committed share is re-highlighted after the reload"
            );
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_add_files_without_selected_share_shows_notice() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, state) = empty_share_db_state();
        let mut session = KeySession::new(state);

        assert!(!session.press_char('A').await);

        let s = session.state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some(p2p_app::fmt::no_share_selected_notice())
        );
        assert!(!s.is_adding_share_files());
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_add_files_empty_path_shows_notice() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('A').await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let s = session.state.lock().await;
        assert!(s.is_adding_share_files(), "empty path keeps editor open");
        assert_eq!(
            s.popup.as_deref(),
            Some(p2p_app::fmt::share_add_file_path_required_notice())
        );
        assert_eq!(
            s.share_prompt_target
                .as_ref()
                .map(|prompt| prompt.share_id.as_str()),
            Some(share_id.as_str())
        );
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_add_files_through_real_keys_keeps_target_and_error_text() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, mut state, first_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        let other = p2p_app::shares::create_share(
            "Other",
            "owner",
            p2p_app::shares::ShareKind::Private,
            false,
            None,
        )
        .expect("create other share");
        state.reload_shares();
        let first_index = state
            .shares
            .iter()
            .position(|share| share.share_id == first_id)
            .expect("first share");
        state.select_share(first_index);
        let mut session = KeySession::new(state);

        let frame = session.frame_text().await;
        assert!(frame.contains("A: add file"), "frame: {frame}");

        assert!(!session.press_char('A').await);
        {
            let s = session.state.lock().await;
            assert!(s.is_adding_share_files());
            assert!(s.is_modal_editor());
            assert_eq!(
                s.share_prompt_target
                    .as_ref()
                    .map(|prompt| prompt.share_id.as_str()),
                Some(first_id.as_str())
            );
        }
        let add_frame = session.frame_text().await;
        assert!(
            add_frame.contains("Add local file to"),
            "frame: {add_frame}"
        );

        // A modal editor owns navigation and the wheel; share shortcuts only
        // type into the prompt and cannot snapshot, bind or grant anything.
        assert!(!session.press_code(KeyCode::Tab).await);
        assert!(!session.press_code(KeyCode::Down).await);
        assert!(
            !session
                .press_mouse(wheel_event(MouseEventKind::ScrollDown))
                .await
        );
        assert!(!session.press_char('s').await);
        assert!(!session.press_char('b').await);
        assert!(!session.press_char('a').await);
        assert_eq!(
            session.state.lock().await.chat_input.lines().join("\n"),
            "sba"
        );
        assert_eq!(session.drain_commands().len(), 0);
        assert_eq!(
            p2p_app::shares::get_share(&first_id)
                .expect("get share")
                .expect("present")
                .revision,
            0
        );
        for _ in 0..3 {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }

        // Simulate a share event that reloads the store and moves the cursor
        // while the prompt is open: Enter must still write the captured share.
        {
            let mut s = session.state.lock().await;
            s.reload_shares();
            let other_index = s
                .shares
                .iter()
                .position(|share| share.share_id == other.share_id)
                .expect("other share");
            s.select_share(other_index);
        }

        let bad_path = "/definitely/not/a/file.txt";
        assert!(!session.type_text(bad_path).await);
        assert!(!session.press_code(KeyCode::Enter).await);
        {
            let s = session.state.lock().await;
            assert!(s.is_adding_share_files());
            assert_eq!(s.chat_input.lines().join("\n"), bad_path);
            assert!(
                s.popup
                    .as_deref()
                    .is_some_and(|hint| hint.starts_with("Could not add share file:"))
            );
            assert_eq!(
                s.share_prompt_target
                    .as_ref()
                    .map(|prompt| prompt.share_id.as_str()),
                Some(first_id.as_str())
            );
        }
        assert!(
            p2p_app::shares::get_share(&first_id)
                .expect("get share")
                .expect("present")
                .manifest
                .is_none(),
            "a rejected path must not write a manifest"
        );
        assert!(
            p2p_app::shares::get_share(&other.share_id)
                .expect("get share")
                .expect("present")
                .manifest
                .is_none(),
            "the moved selection must never become the write target"
        );
        for _ in 0..bad_path.chars().count() {
            assert!(!session.press_code(KeyCode::Backspace).await);
        }

        let source_dir = TempDir::new().expect("source dir");
        let source_path = source_dir.path().join("new.txt");
        std::fs::write(&source_path, b"gamma").expect("write source");
        let source = source_path.to_string_lossy().into_owned();
        assert!(!session.type_text(&source).await);
        assert!(!session.press_code(KeyCode::Enter).await);

        let stored = p2p_app::shares::get_share(&first_id)
            .expect("get share")
            .expect("present");
        assert_eq!(stored.revision, 1);
        let manifest = stored.manifest.expect("manifest");
        assert_eq!(manifest.share_id, first_id);
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].path, "new.txt");
        assert_eq!(manifest.entries[0].size, 5);
        assert_eq!(
            manifest.entries[0].file_id,
            p2p_app::files::hash_bytes(b"gamma")
        );
        assert!(
            p2p_app::shares::get_share(&other.share_id)
                .expect("get share")
                .expect("present")
                .manifest
                .is_none(),
            "the other share stays untouched"
        );
        {
            let s = session.state.lock().await;
            assert!(!s.is_adding_share_files());
            assert!(s.share_prompt_target.is_none());
            assert!(
                s.share_event_notice
                    .as_deref()
                    .is_some_and(|notice| notice.starts_with("Added 1 file(s) to"))
            );
            assert_eq!(
                s.shares
                    .get(s.share_selection)
                    .map(|share| share.share_id.as_str()),
                Some(first_id.as_str()),
                "the committed share is re-highlighted after the reload"
            );
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_add_files_symlink_requires_explicit_confirmation() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Private, false, &[]);
        state.reload_shares();
        let share_index = state
            .shares
            .iter()
            .position(|share| share.share_id == share_id)
            .expect("share");
        state.select_share(share_index);
        let mut session = KeySession::new(state);

        let dir = TempDir::new().expect("dir");
        let target = dir.path().join("secret.txt");
        std::fs::write(&target, b"secret").expect("write target");
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let source = link.to_string_lossy().into_owned();

        assert!(!session.press_char('A').await);
        assert!(!session.type_text(&source).await);
        assert!(!session.press_code(KeyCode::Enter).await);

        {
            let s = session.state.lock().await;
            assert!(s.is_adding_share_files(), "add prompt should stay open");
            assert!(
                s.share_symlink_override_prompt.is_some(),
                "symlink rejection should arm confirmation"
            );
            assert!(
                s.popup
                    .as_ref()
                    .is_none_or(|p| !p.contains("Could not add share file")),
                "symlink rejection should show confirmation, not generic error"
            );
        }
        assert_eq!(
            p2p_app::shares::get_share(&share_id)
                .expect("get")
                .expect("present")
                .revision,
            0,
            "default symlink rejection must not stage bytes"
        );

        // Cancel leaves manifest unchanged and clears only the override prompt.
        assert!(!session.press_char('n').await);
        {
            let s = session.state.lock().await;
            assert!(s.share_symlink_override_prompt.is_none());
            assert!(s.is_adding_share_files());
        }
        assert_eq!(
            p2p_app::shares::get_share(&share_id)
                .expect("get")
                .expect("present")
                .revision,
            0
        );

        // Retry and confirm the explicit override.
        assert!(!session.press_code(KeyCode::Enter).await);
        assert!(
            session
                .state
                .lock()
                .await
                .share_symlink_override_prompt
                .is_some()
        );
        assert!(!session.press_char('y').await);

        let stored = p2p_app::shares::get_share(&share_id)
            .expect("get")
            .expect("present");
        assert_eq!(stored.revision, 1);
        let manifest = stored.manifest.expect("manifest");
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].path, "link.txt");
        assert_eq!(
            manifest.entries[0].file_id,
            p2p_app::files::hash_bytes(b"secret")
        );
        {
            let s = session.state.lock().await;
            assert!(!s.is_adding_share_files());
            assert!(s.share_symlink_override_prompt.is_none());
        }
        assert_eq!(session.drain_commands().len(), 0);
    });
    close_share_grant_db();
}

#[test]
#[serial]
fn test_share_bind_snapshot_and_publish_keys_are_inert_while_a_prompt_is_open() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let (_db_dir, mut state, share_id) =
            share_db_state("owner", p2p_app::shares::ShareKind::Public, false, &[]);
        state.connected.on_peer_connected("peer-a".to_string());
        state.clamp_share_device_selection(None);
        let mut session = KeySession::new(state);

        assert!(!session.press_char('b').await);
        assert!(!session.press_char('s').await);
        assert!(!session.press_char('u').await);
        assert_eq!(session.drain_commands().len(), 0);
        let stored = p2p_app::shares::get_share(&share_id)
            .expect("get share")
            .expect("present");
        assert_eq!(stored.revision, 0, "s must not snapshot inside the editor");
        assert_eq!(
            stored.local_root, None,
            "u must not publish inside the editor"
        );

        assert!(!session.press_code(KeyCode::Esc).await);
        assert!(!session.state.lock().await.is_binding_share());
        assert_eq!(
            p2p_app::shares::get_share(&share_id)
                .expect("get share")
                .expect("present")
                .local_root,
            None,
            "Esc must leave the canonical store untouched"
        );
    });
    close_share_grant_db();
}

// ── owner-side contact nickname editor ───────────────────────────────────

fn contacts_tab_index(state: &AppState) -> usize {
    (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(idx),
                TabContent::Contacts
            )
        })
        .unwrap_or(0)
}

fn user_contact_row(
    contact_id: &str,
    display_name: &str,
    peer_id: &str,
) -> p2p_app::contacts::ContactRow {
    p2p_app::contacts::ContactRow {
        contact_id: contact_id.to_string(),
        is_user: true,
        display_name: display_name.to_string(),
        device_count: 1,
        device_rows: vec![p2p_app::contacts::ContactDevice {
            peer_id: peer_id.to_string(),
            display_name: display_name.to_string(),
            received_nickname: None,
            local_nickname: None,
            first_seen: "2024-01-01 12:00:00".to_string(),
            last_seen: "2024-01-02 12:00:00".to_string(),
        }],
        dm_count: 0,
        broadcast_sent_to_peer: 0,
        first_seen: "2024-01-01 12:00:00".to_string(),
        last_seen: "2024-01-02 12:00:00".to_string(),
    }
}

/// Isolated DB with this install provisioned and one foreign user bound to a
/// device, so `resort_peers` sees the same rows the running app would.
fn with_contact_nickname_db(f: impl FnOnce()) {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::identity::provision_my_user(None, None).expect("provision");

    let account = libp2p_identity::Keypair::generate_ed25519();
    p2p_app::identity::save_user(
        "alice",
        &account.public().encode_protobuf(),
        Some("alice"),
        Some("alice"),
    )
    .expect("save alice");
    let device_pubkey = [0xAB; 32];
    let mut claim = b"alice".to_vec();
    claim.extend_from_slice(&device_pubkey);
    claim.extend_from_slice(b"contact-nickname-claim");
    let signature = account.sign(&claim).expect("sign claim");
    p2p_app::peers::save_peer("alice-device", &[]).expect("save peer");
    p2p_app::identity::save_device_binding(
        "alice",
        "alice-device",
        &device_pubkey,
        "contact-nickname-claim",
        &signature,
        None,
    )
    .expect("bind alice device");

    f();
    p2p_app::db::reset_db_url();
}

fn alice_contacts_state() -> AppState {
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.peers.push_back(p2p_app::PeerRecord {
        peer_id: "alice-device".to_string(),
        first_seen: "2024-01-01 12:00:00".to_string(),
        last_seen: "2024-01-02 12:00:00".to_string(),
    });
    state.resort_peers();
    assert_eq!(state.contacts.len(), 1, "alice is the only contact");
    assert!(state.contacts[0].is_user, "alice is bound to a user");
    assert_eq!(state.contacts[0].contact_id, "alice");
    state
}

#[tokio::test]
async fn test_ctrl_n_opens_contact_nickname_editor_only_on_a_user_row() {
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.contacts = vec![user_contact_row("alice", "Alice", "alice-device")];
    let mut session = KeySession::new(state);

    assert!(!session.press_ctrl_char('n').await);
    {
        let s = session.state.lock().await;
        assert!(s.is_editing_contact_nickname());
        assert_eq!(
            s.contact_nickname_prompt,
            Some(crate::tui::state::ContactNicknamePrompt {
                contact_user_id: "alice".to_string(),
                display_name: "Alice".to_string(),
            })
        );
        assert_eq!(s.chat_input.lines().join(""), "");
    }
    let frame = session.frame_text().await;
    assert!(
        frame.contains("Contact Nickname (Alice) - Enter to save (empty clears), Esc to cancel"),
        "missing live contact-nickname title in frame: {frame}"
    );
}

#[tokio::test]
async fn test_ctrl_n_does_not_target_device_or_unbound_rows() {
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.contacts = vec![user_contact_row("alice", "Alice", "alice-device")];
    state.expanded_contact_ids.insert("alice".to_string());
    state.peer_selection = 1; // the expanded device row, not the contact row
    let mut session = KeySession::new(state);

    assert!(!session.press_ctrl_char('n').await);
    {
        let s = session.state.lock().await;
        assert!(!s.is_editing_contact_nickname());
        assert_eq!(
            s.popup.as_deref(),
            Some("Nickname: select a user contact first")
        );
    }

    {
        let mut s = session.state.lock().await;
        s.popup = None;
        s.expanded_contact_ids.clear();
        s.peer_selection = 0;
        let mut row = user_contact_row("device-peer", "Device", "device-peer");
        row.is_user = false;
        s.contacts = vec![row];
    }
    assert!(!session.press_ctrl_char('n').await);
    let s = session.state.lock().await;
    assert!(!s.is_editing_contact_nickname());
    assert_eq!(
        s.popup.as_deref(),
        Some("Nickname: select a user contact first")
    );
}

#[test]
#[serial]
fn test_contact_nickname_editor_saves_and_clears_through_canonical_writer() {
    with_contact_nickname_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let mut session = KeySession::new(alice_contacts_state());
            assert!(!session.press_ctrl_char('n').await);
            assert!(!session.type_text("Alice-Custom").await);
            assert!(!session.press_code(KeyCode::Enter).await);
            {
                let s = session.state.lock().await;
                assert!(!s.is_editing_contact_nickname());
                assert_eq!(s.popup, None);
                assert!(
                    s.contacts[0].display_name.contains("Alice-Custom"),
                    "roster was not rebuilt from SQLite: {}",
                    s.contacts[0].display_name
                );
            }
            let owner = p2p_app::identity::my_user_id()
                .expect("my user id")
                .expect("provisioned user");
            let stored = p2p_app::identity::list_contacts(&owner).expect("list contacts");
            let alice = stored
                .iter()
                .find(|contact| contact.contact_user_id == "alice")
                .expect("alice contact");
            assert_eq!(alice.nickname_override.as_deref(), Some("Alice-Custom"));

            // Empty submission is a clear, not a no-op.
            assert!(!session.press_ctrl_char('n').await);
            assert!(!session.press_code(KeyCode::Enter).await);
            {
                let s = session.state.lock().await;
                assert!(!s.is_editing_contact_nickname());
                assert!(
                    !s.contacts[0].display_name.contains("Alice-Custom"),
                    "cleared override still rendered: {}",
                    s.contacts[0].display_name
                );
            }
            let stored = p2p_app::identity::list_contacts(&owner).expect("list contacts");
            let alice = stored
                .iter()
                .find(|contact| contact.contact_user_id == "alice")
                .expect("alice contact");
            assert_eq!(alice.nickname_override, None);
        });
    });
}

#[test]
#[serial]
fn test_contact_nickname_editor_rejects_invalid_name_and_esc_cancels() {
    with_contact_nickname_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let mut session = KeySession::new(alice_contacts_state());
            assert!(!session.press_ctrl_char('n').await);
            assert!(!session.type_text("bad name").await);
            assert!(!session.press_code(KeyCode::Enter).await);
            {
                let s = session.state.lock().await;
                assert!(
                    s.is_editing_contact_nickname(),
                    "invalid input keeps editor"
                );
                assert!(
                    s.popup
                        .as_deref()
                        .is_some_and(|p| p.contains("invalid contact nickname")),
                    "missing validation hint: {:?}",
                    s.popup
                );
            }
            let owner = p2p_app::identity::my_user_id()
                .expect("my user id")
                .expect("provisioned user");
            let stored = p2p_app::identity::list_contacts(&owner).expect("list contacts");
            assert!(
                stored
                    .iter()
                    .find(|contact| contact.contact_user_id == "alice")
                    .and_then(|contact| contact.nickname_override.as_deref())
                    .is_none(),
                "invalid nickname must never be persisted"
            );

            // Esc unwinds one layer at a time: first the hint, then the editor.
            assert!(!session.press_code(KeyCode::Esc).await);
            assert!(session.state.lock().await.is_editing_contact_nickname());
            assert!(!session.press_code(KeyCode::Esc).await);
            let s = session.state.lock().await;
            assert!(!s.is_editing_contact_nickname());
            assert_eq!(s.contact_nickname_prompt, None);
            assert_eq!(s.popup, None);
        });
    });
}

/// Self-nicknaming is refused in the canonical writer, so the TUI must not even
/// open the editor for this install's own user row: the sibling-device row is a
/// user contact, but it is not a nickname target.
#[tokio::test]
async fn test_ctrl_n_skips_own_user_contact_row() {
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.own_user_id = Some("me".to_string());
    state.contacts = vec![
        user_contact_row("me", "My Other Device", "me-device"),
        user_contact_row("alice", "Alice", "alice-device"),
    ];
    let mut session = KeySession::new(state);

    assert!(!session.press_ctrl_char('n').await);
    let s = session.state.lock().await;
    assert!(!s.is_editing_contact_nickname());
    assert_eq!(
        s.popup.as_deref(),
        Some("Nickname: select a user contact first")
    );
}

/// Bare `n` is still the Contacts name-sort shortcut; only the Ctrl chord opens
/// the owner-side nickname editor.
#[tokio::test]
async fn test_bare_n_still_sorts_contacts_by_name() {
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.contacts = vec![user_contact_row("alice", "Alice", "alice-device")];
    state.peer_sort_column = 2;
    let mut session = KeySession::new(state);

    assert!(!session.press_char('n').await);
    let s = session.state.lock().await;
    assert_eq!(s.peer_sort_column, 0, "bare n must select the name column");
    assert!(!s.is_editing_contact_nickname());
    assert_eq!(s.contact_nickname_prompt, None);
}

/// The Ctrl chord never steals text from another modal editor or the inline
/// Contacts search box (both of which own the keyboard independently).
#[tokio::test]
async fn test_ctrl_n_is_inert_while_another_editor_owns_input() {
    // Another modal editor keeps its own draft; Ctrl+N is swallowed.
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.contacts = vec![user_contact_row("alice", "Alice", "alice-device")];
    state.own_nickname.clear();
    state.begin_self_nickname_edit();
    state.chat_input.insert_str("my draft");
    let mut session = KeySession::new(state);
    assert!(!session.press_ctrl_char('n').await);
    {
        let s = session.state.lock().await;
        assert!(s.is_editing_nickname());
        assert!(!s.is_editing_contact_nickname());
        assert_eq!(s.chat_input.lines().join(""), "my draft");
    }

    // The inline Contacts search keeps its query; Ctrl+N must not open a modal.
    let mut state = test_app_state();
    state.active_tab = contacts_tab_index(&state);
    state.contacts = vec![user_contact_row("alice", "Alice", "alice-device")];
    state.begin_contact_search();
    state.set_contact_search("ali");
    let mut session = KeySession::new(state);
    assert!(!session.press_ctrl_char('n').await);
    let s = session.state.lock().await;
    assert!(s.is_searching_contacts());
    assert!(!s.is_editing_contact_nickname());
    assert_eq!(s.contact_search, "ali");
}

/// An open contact-nickname editor owns Tab and the pointer just like every
/// other modal prompt: neither can switch tabs or move the selection behind it.
#[tokio::test]
async fn test_contact_nickname_editor_swallows_tab_and_mouse() {
    fn nickname_editor_state() -> AppState {
        let mut state = test_app_state();
        state.active_tab = contacts_tab_index(&state);
        state.contacts = vec![
            user_contact_row("alice", "Alice", "alice-device"),
            user_contact_row("bob", "Bob", "bob-device"),
        ];
        state.begin_contact_nickname_edit(crate::tui::state::ContactNicknamePrompt {
            contact_user_id: "alice".to_string(),
            display_name: "Alice".to_string(),
        });
        state.chat_input.insert_str("Alice-Custom");
        state
    }

    // Tab cannot cycle away while the editor is armed.
    let mut session = KeySession::new(nickname_editor_state());
    assert!(!session.press_code(KeyCode::Tab).await);
    let s = session.state.lock().await;
    assert_eq!(s.active_tab, contacts_tab_index(&s));
    assert!(s.is_editing_contact_nickname());
    drop(s);

    // Neither a wheel nor a tab-title click reaches the roster/tab bar.
    assert_mouse_is_inert(
        nickname_editor_state(),
        "Contact Nickname (Alice)",
        1,
        |s| {
            assert!(s.is_editing_contact_nickname());
            assert_eq!(
                s.contact_nickname_prompt
                    .as_ref()
                    .map(|p| p.contact_user_id.as_str()),
                Some("alice")
            );
            assert_eq!(s.chat_input.lines().join(""), "Alice-Custom");
            assert_eq!(s.active_tab, contacts_tab_index(s));
        },
    )
    .await;
}

/// A rejected name keeps the prompt open with the writer's error; the first
/// correction key dismisses the hint and still edits, and a corrected name
/// commits through the canonical writer on the next Enter.
#[test]
#[serial]
fn test_contact_nickname_editor_corrects_invalid_name_then_saves() {
    with_contact_nickname_db(|| {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let mut session = KeySession::new(alice_contacts_state());
            assert!(!session.press_ctrl_char('n').await);
            assert!(!session.type_text("bad name").await);
            assert!(!session.press_code(KeyCode::Enter).await);
            {
                let s = session.state.lock().await;
                assert!(s.is_editing_contact_nickname());
                assert!(s.popup.is_some());
            }

            for _ in 0.."bad name".chars().count() {
                assert!(!session.press_code(KeyCode::Backspace).await);
            }
            assert!(!session.type_text("Alice-2").await);
            assert!(!session.press_code(KeyCode::Enter).await);

            {
                let s = session.state.lock().await;
                assert!(!s.is_editing_contact_nickname());
                assert_eq!(s.popup, None);
                assert!(
                    s.contacts[0].display_name.contains("Alice-2"),
                    "corrected display name not rendered: {}",
                    s.contacts[0].display_name
                );
            }
            let owner = p2p_app::identity::my_user_id()
                .expect("my user id")
                .expect("provisioned user");
            let stored = p2p_app::identity::list_contacts(&owner).expect("list contacts");
            assert_eq!(
                stored
                    .iter()
                    .find(|contact| contact.contact_user_id == "alice")
                    .and_then(|contact| contact.nickname_override.as_deref()),
                Some("Alice-2")
            );
        });
    });
}

#[tokio::test]
#[serial]
async fn test_log_tab_c_clears_logs_and_resets_scroll() {
    p2p_app::logging::clear_tui_logs();
    p2p_app::logging::push_log("line 1");
    p2p_app::logging::push_log("line 2");

    let mut app = test_app_state();
    let log_tab = (0..app.dynamic_tabs.total_tab_count())
        .find(|i| matches!(app.dynamic_tabs.tab_index_to_content(*i), TabContent::Log))
        .expect("Log tab exists");
    app.switch_to_tab(log_tab);
    app.log_scroll_offset = 5;
    app.auto_scroll.log = false;

    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);
    let (render_tx, mut render_rx) = mpsc::channel(1);

    let exited = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    assert!(!exited);
    let s = state.lock().await;
    let logs = p2p_app::logging::get_tui_logs();
    assert!(
        !logs
            .iter()
            .any(|l| l.contains("line 1") || l.contains("line 2")),
        "cleared logs still contained test lines: {logs:?}"
    );
    assert_eq!(s.log_scroll_offset, 0);
    assert!(s.auto_scroll.log);
    drop(s);
    assert!(render_rx.try_recv().is_ok());
    p2p_app::logging::clear_tui_logs();
}

#[tokio::test]
async fn test_tab_cycles_tabs() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    let before = state.lock().await.active_tab;
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Tab, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let after = state.lock().await.active_tab;
    assert_ne!(before, after, "Tab should cycle tabs");
}

#[tokio::test]
async fn test_backtab_cycles_tabs() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    let before = state.lock().await.active_tab;
    let _ = process_key_event(
        KeyEvent::new(KeyCode::BackTab, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let after = state.lock().await.active_tab;
    assert_ne!(before, after, "BackTab should cycle tabs");
}

#[tokio::test]
async fn test_typing_updates_chat_input() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    for c in "hi".chars() {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let text = state.lock().await.chat_input.lines().join("\n");
    assert_eq!(text, "hi");
}

#[tokio::test]
async fn test_backspace_deletes_chat_input() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    for c in "hi".chars() {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let text = state.lock().await.chat_input.lines().join("\n");
    assert_eq!(text, "h");
}

#[tokio::test]
async fn test_esc_in_chat_keeps_input() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    state.lock().await.chat_input.insert_str("hi");
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let text = state.lock().await.chat_input.lines().join("\n");
    assert_eq!(text, "hi");
}

#[tokio::test]
async fn test_enter_on_empty_chat_input_does_not_send() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    assert!(
        swarm_cmd_rx.try_recv().is_err(),
        "no message should be sent"
    );
}

#[tokio::test]
async fn test_enter_on_chat_input_clears_draft() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);
    let (render_tx, _) = mpsc::channel(1);
    for c in "hello".chars() {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let text = state.lock().await.chat_input.lines().join("\n");
    assert!(text.is_empty(), "draft should clear after send");
    let _ = swarm_cmd_rx.try_recv();
}

#[tokio::test]
async fn test_left_arrow_moves_cursor_and_allows_insert() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    for c in "hi".chars() {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Left, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('X'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let text = state.lock().await.chat_input.lines().join("\n");
    assert_eq!(text, "hXi");
}

#[tokio::test]
async fn test_q_types_in_chat_does_not_quit() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert_eq!(s.chat_input.lines().join("\n"), "q");
    // No quit signal: the app is still running (state exists) and 'q' was typed.
}

#[tokio::test]
async fn test_typing_text_updates_chat_input() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    for c in ['h', 'i'] {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let s = state.lock().await;
    assert_eq!(s.chat_input.lines().join("\n"), "hi");
}

#[tokio::test]
async fn test_type_then_backspace_updates_chat_input() {
    let state = Arc::new(Mutex::new(app_state_with_peers(2)));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let (render_tx, _) = mpsc::channel(1);
    for c in ['h', 'i', '!'] {
        let _ = process_key_event(
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::empty()),
            &state,
            &swarm_cmd_tx,
            &render_tx,
        )
        .await;
    }
    let _ = process_key_event(
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::empty()),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let s = state.lock().await;
    assert_eq!(s.chat_input.lines().join("\n"), "hi");
}

#[tokio::test]
async fn test_enter_with_text_clears_input_and_renders() {
    let mut s = test_app_state();
    s.input_mode = p2p_app::InputMode::Chat;
    let state = Arc::new(Mutex::new(s));
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(8);
    let (render_tx, mut render_rx) = mpsc::channel(8);

    let _ = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;
    let _ = process_input_event(
        InputEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        &state,
        &swarm_cmd_tx,
        &render_tx,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.chat_input.lines().join(""), "");
    assert!(render_rx.try_recv().is_ok());
}
