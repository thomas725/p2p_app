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
use crate::tui::command_events::{
    handle_group_invite, handle_group_message, handle_peer_lookup_result, handle_receipt,
    process_swarm_event,
};
#[cfg(feature = "mdns")]
use crate::tui::event_appliers::apply_peer_discovered_state;
use crate::tui::event_appliers::{
    add_peer_to_state_list, apply_broadcast_to_state, apply_dm_to_state,
    apply_group_message_to_state, apply_peer_connected_count, apply_peer_disconnected_count,
    apply_receipt_to_state, handle_incoming_message, is_dm_receipt, queue_notification,
    sort_peers_by_last_seen, upsert_peer_last_seen,
};
use crate::tui::state::AppState;
use crate::tui::test_helpers::{KeySession, test_app_state};
use crossterm::event::KeyCode;
use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl as _};
use p2p_app::types::{MAX_DM_HISTORY, MAX_MESSAGE_HISTORY};
use p2p_app::{CallSignalKind, DisplayMessage, MessageEvent, PeerRecord, SwarmEvent};
use serial_test::serial;
use std::collections::VecDeque;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::{Mutex, mpsc};

// ── sort_peers_by_last_seen ──────────────────────────────────────────────

#[test]
fn test_sort_peers_empty() {
    let mut state = test_app_state();
    sort_peers_by_last_seen(&mut state);
    assert_eq!(state.peers.len(), 0);
}

#[test]
fn test_sort_peers_sorts_by_last_seen_desc() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "old".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "new".to_string(),
        first_seen: "2024-06-01 12:00:00".into(),
        last_seen: "2024-06-01 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "mid".to_string(),
        first_seen: "2024-03-01 12:00:00".into(),
        last_seen: "2024-03-01 12:00:00".into(),
    });
    sort_peers_by_last_seen(&mut state);
    let ids: Vec<&str> = state.peers.iter().map(|p| p.peer_id.as_str()).collect();
    assert_eq!(ids, vec!["new", "mid", "old"]);
}

#[test]
fn test_sort_peers_same_last_seen() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "a".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "b".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    sort_peers_by_last_seen(&mut state);
    // Stable sort preserves original order for equal last_seen
    let ids: Vec<&str> = state.peers.iter().map(|p| p.peer_id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
}

// ── upsert_peer_last_seen ────────────────────────────────────────────────

#[test]
fn test_upsert_peer_adds_new_peer() {
    let mut state = test_app_state();
    let seen =
        chrono::NaiveDateTime::parse_from_str("2024-06-15 14:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
    upsert_peer_last_seen(&mut state, "peer-new", seen);
    assert_eq!(state.peers.len(), 1);
    assert_eq!(state.peers[0].peer_id, "peer-new");
    assert_eq!(state.peers[0].last_seen, "2024-06-15 14:30:00");
}

#[test]
fn test_upsert_peer_updates_existing() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "peer-exist".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    let later =
        chrono::NaiveDateTime::parse_from_str("2024-12-01 18:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    upsert_peer_last_seen(&mut state, "peer-exist", later);
    assert_eq!(state.peers.len(), 1);
    assert_eq!(state.peers[0].last_seen, "2024-12-01 18:00:00");
}

#[test]
fn test_upsert_peer_moves_to_front_when_latest() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "old".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "new".to_string(),
        first_seen: "2024-06-01 12:00:00".into(),
        last_seen: "2024-06-01 12:00:00".into(),
    });
    let later =
        chrono::NaiveDateTime::parse_from_str("2024-12-01 18:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    upsert_peer_last_seen(&mut state, "old", later);
    // "old" should now be first (latest last_seen)
    assert_eq!(state.peers[0].peer_id, "old");
    assert_eq!(state.peers[0].last_seen, "2024-12-01 18:00:00");
}

#[test]
fn test_upsert_peer_updates_peer_selection() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "a".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "b".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    assert_eq!(state.peer_selection, 0);
    let seen =
        chrono::NaiveDateTime::parse_from_str("2024-06-01 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    upsert_peer_last_seen(&mut state, "a", seen);
    // "a" moves to front but peer_selection should still point to it
    assert_eq!(state.peer_selection, 0);
}

// ── apply_broadcast_to_state ─────────────────────────────────────────────

#[test]
fn test_apply_broadcast_to_state_adds_message() {
    let mut state = test_app_state();
    state
        .local_nicknames
        .insert("p1".to_string(), "Alice".to_string());
    let msg = apply_broadcast_to_state(
        &mut state,
        "hello",
        "p1",
        None,
        Some("m1".to_string()),
        None,
    );
    assert_eq!(state.messages.len(), 1);
    assert!(msg.contains("Alice"));
    assert!(msg.contains("hello"));
    assert_eq!(state.message_ids[0], Some("m1".to_string()));
    assert_eq!(state.messages[0].sender_peer_id, Some("p1".to_string()));
}

#[test]
fn test_apply_broadcast_to_state_renders_quoted_header() {
    let mut state = test_app_state();
    let reply = p2p_app::ReplyRef::new(
        "m-old".to_string(),
        "Alice (abc)".to_string(),
        "earlier text",
    );
    let msg = apply_broadcast_to_state(
        &mut state,
        "reply",
        "p1",
        None,
        Some("m2".to_string()),
        Some(&reply),
    );
    assert!(
        msg.starts_with("↳ Alice (abc): earlier text\n"),
        "live rows render the immutable snapshot: {msg}"
    );
    assert!(msg.contains("reply"));
}

#[test]
fn test_apply_broadcast_to_state_trims_history() {
    let mut state = test_app_state();
    // Override MAX_MESSAGE_HISTORY by filling messages up to 2 below the limit
    for _ in 0..MAX_MESSAGE_HISTORY.saturating_sub(2) {
        state.messages.push_back(DisplayMessage {
            text: "old".to_string(),
            sender_peer_id: None,
        });
        state.message_ids.push_back(None);
    }
    // Add 3 more to trigger trimming
    apply_broadcast_to_state(&mut state, "a", "p1", None, None, None);
    apply_broadcast_to_state(&mut state, "b", "p1", None, None, None);
    apply_broadcast_to_state(&mut state, "c", "p1", None, None, None);
    assert!(state.messages.len() <= MAX_MESSAGE_HISTORY);
    assert!(state.messages.len() >= MAX_MESSAGE_HISTORY.saturating_sub(1));
}

#[test]
fn test_apply_broadcast_to_state_with_latency() {
    let mut state = test_app_state();
    let msg = apply_broadcast_to_state(&mut state, "ping", "p1", Some("10ms"), None, None);
    assert!(msg.contains("10ms"));
}

#[test]
fn test_apply_broadcast_increments_unread_when_scrolled_up() {
    let mut state = test_app_state();
    state.auto_scroll.chat = false;
    state.chat_unread_count = 0;
    apply_broadcast_to_state(&mut state, "a", "p1", None, None, None);
    apply_broadcast_to_state(&mut state, "b", "p1", None, None, None);
    assert_eq!(state.chat_unread_count, 2);
}

#[test]
fn test_apply_broadcast_no_unread_when_at_bottom() {
    let mut state = test_app_state();
    state.auto_scroll.chat = true;
    state.chat_unread_count = 0;
    apply_broadcast_to_state(&mut state, "a", "p1", None, None, None);
    assert_eq!(state.chat_unread_count, 0);
}

// ── apply_dm_to_state ────────────────────────────────────────────────────

#[test]
fn test_apply_dm_to_state_adds_message_and_tab() {
    let mut state = test_app_state();
    state
        .received_nicknames
        .insert("p2".to_string(), "Bob".to_string());
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    let msg = apply_dm_to_state(&mut state, "hey", "p2", None, Some("dm1".to_string()), None);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before + 1);
    // A live DM auto-opens its tab through the canonical path, so both panes
    // are scrollable on the very next keypress, before any frame is drawn.
    // `auto_scroll` makes the renderer show the tail regardless of the offset.
    assert_eq!(state.dm_scroll_state.get("p2"), Some(&(0, true)));
    assert_eq!(state.dm_broadcast_scroll_state.get("p2"), Some(&(0, true)));
    assert!(state.dm_messages.contains_key("p2"));
    assert_eq!(state.dm_messages["p2"].len(), 1);
    assert!(msg.contains("Bob"));
    assert!(msg.contains("hey"));
    assert_eq!(state.dm_message_ids["p2"][0], Some("dm1".to_string()));
}

#[test]
fn test_apply_dm_to_state_trims_history() {
    let mut state = test_app_state();
    for i in 0..MAX_DM_HISTORY {
        apply_dm_to_state(&mut state, &format!("msg-{i}"), "peer-dm", None, None, None);
    }
    assert_eq!(state.dm_messages["peer-dm"].len(), MAX_DM_HISTORY);
    apply_dm_to_state(&mut state, "overflow", "peer-dm", None, None, None);
    assert_eq!(state.dm_messages["peer-dm"].len(), MAX_DM_HISTORY);
    // First message should have been "msg-0" but it was popped; now it's "msg-1"
    assert!(state.dm_messages["peer-dm"][0].contains("msg-1"));
    // Last message should be "overflow"
    assert!(state.dm_messages["peer-dm"][MAX_DM_HISTORY - 1].contains("overflow"));
}

#[test]
fn test_apply_dm_to_state_multiple_peers() {
    let mut state = test_app_state();
    apply_dm_to_state(&mut state, "hi", "pa", None, None, None);
    apply_dm_to_state(&mut state, "ho", "pb", None, None, None);
    assert_eq!(state.dm_messages.len(), 2);
    assert_eq!(state.dm_messages["pa"].len(), 1);
    assert_eq!(state.dm_messages["pb"].len(), 1);
}

#[test]
fn test_apply_dm_increments_unread_only_when_scrolled_up() {
    let mut state = test_app_state();
    // No scroll state yet: the conversation is implicitly pinned to the tail.
    apply_dm_to_state(&mut state, "first", "p1", None, None, None);
    assert_eq!(state.dm_unread_count.get("p1").copied(), None);

    state.dm_scroll_state.insert("p1".to_string(), (0, false));
    apply_dm_to_state(&mut state, "second", "p1", None, None, None);
    apply_dm_to_state(&mut state, "third", "p1", None, None, None);
    assert_eq!(state.dm_unread_count.get("p1").copied(), Some(2));

    // A different peer at the bottom must not inherit the marker.
    apply_dm_to_state(&mut state, "other", "p2", None, None, None);
    assert_eq!(state.dm_unread_count.get("p2").copied(), None);
}

// ── apply_group_message_to_state ─────────────────────────────────────────

#[test]
fn test_group_message_preserves_scroll_position_when_scrolled_up() {
    let mut state = test_app_state();
    state
        .dynamic_tabs
        .add_group_tab("g1".to_string(), "Group".to_string());
    state
        .group_scroll_state
        .insert("g1".to_string(), (3, false));

    apply_group_message_to_state(&mut state, "g1", "hello", "peer", None, None);

    // The reader's position is untouched and the message is counted unread.
    assert_eq!(
        state.group_scroll_state.get("g1").copied(),
        Some((3, false))
    );
    assert_eq!(state.group_unread_count.get("g1").copied(), Some(1));
    assert_eq!(state.group_messages["g1"].len(), 1);
}

#[test]
fn test_group_message_follows_tail_without_unread_when_at_bottom() {
    let mut state = test_app_state();
    state
        .dynamic_tabs
        .add_group_tab("g1".to_string(), "Group".to_string());

    apply_group_message_to_state(&mut state, "g1", "hello", "peer", None, None);

    // No forced state write: auto-scroll rendering follows the tail on its own.
    assert!(!state.group_scroll_state.contains_key("g1"));
    assert_eq!(state.group_unread_count.get("g1").copied(), None);
}

#[test]
fn test_group_message_ignored_for_closed_group() {
    let mut state = test_app_state();
    apply_group_message_to_state(&mut state, "g1", "hello", "peer", None, None);
    assert!(!state.group_messages.contains_key("g1"));
    assert_eq!(state.group_unread_count.len(), 0);
}

#[test]
fn test_handle_group_message_persists_received_nickname() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state
            .group_messages
            .insert("g1".to_string(), VecDeque::new());
        let state = Arc::new(Mutex::new(state));
        handle_group_message(
            &state,
            p2p_app::GroupMessageEvent {
                group_id: "g1".to_string(),
                content: "hello".to_string(),
                peer_id: "peer-g".to_string(),
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
            },
        )
        .await;
        let s = state.lock().await;
        assert_eq!(
            s.received_nicknames.get("peer-g"),
            Some(&"Alice".to_string())
        );
        drop(s);
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-g").unwrap(),
            Some("Alice".to_string())
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_group_message_nickname_only_returns_early() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state
            .dynamic_tabs
            .add_group_tab("g1".to_string(), "Group".to_string());
        state
            .group_messages
            .insert("g1".to_string(), VecDeque::new());
        let state = Arc::new(Mutex::new(state));
        handle_group_message(
            &state,
            p2p_app::GroupMessageEvent {
                group_id: "g1".to_string(),
                content: String::new(),
                peer_id: "peer-g-nick".to_string(),
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
            },
        )
        .await;
        let s = state.lock().await;
        assert_eq!(
            s.received_nicknames.get("peer-g-nick"),
            Some(&"Alice".to_string())
        );
        assert!(
            s.group_messages
                .get("g1")
                .is_none_or(std::collections::VecDeque::is_empty),
            "nickname-only group message should not create a chat row"
        );
        drop(s);
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-g-nick").unwrap(),
            Some("Alice".to_string())
        );
    });
    p2p_app::db::reset_db_url();
}

// ── is_dm_receipt ────────────────────────────────────────────────────────

#[test]
fn test_is_dm_receipt_true_when_msg_id_in_dm() {
    let mut state = test_app_state();
    state.dm_message_ids.insert(
        "p1".to_string(),
        VecDeque::from([Some("dm-1".to_string()), Some("dm-2".to_string())]),
    );
    assert!(is_dm_receipt(&state, "dm-1"));
    assert!(is_dm_receipt(&state, "dm-2"));
}

#[test]
fn test_is_dm_receipt_false_when_not_found() {
    let state = test_app_state();
    assert!(!is_dm_receipt(&state, "nonexistent"));
}

#[test]
fn test_is_dm_receipt_false_for_broadcast_msg_id() {
    let mut state = test_app_state();
    state.message_ids.push_back(Some("bcast-1".to_string()));
    assert!(!is_dm_receipt(&state, "bcast-1"));
}

/// A receipt for a message sent in an earlier session has no in-memory id. The
/// handler must classify it from SQLite, both for the live tick and for the
/// receipt kind stored on disk.
#[test]
fn test_handle_receipt_classifies_db_known_messages() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let dm = p2p_app::messages::save_message_with_meta(
        "outgoing dm",
        None,
        "chat",
        true,
        Some("peer-b"),
        p2p_app::messages::MessageMeta {
            msg_id: Some("dm-ack".to_string()),
            ..p2p_app::messages::MessageMeta::default()
        },
    )
    .unwrap();
    p2p_app::messages::mark_message_sent(dm.id).unwrap();
    let broadcast = p2p_app::messages::save_message_with_meta(
        "outgoing broadcast",
        None,
        "chat",
        false,
        None,
        p2p_app::messages::MessageMeta {
            msg_id: Some("bc-ack".to_string()),
            ..p2p_app::messages::MessageMeta::default()
        },
    )
    .unwrap();
    p2p_app::messages::mark_message_sent(broadcast.id).unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        // Empty transcript: these ids are known only to the DB, like after a
        // restart or before the DM tab has ever been opened.
        let state = Arc::new(Mutex::new(test_app_state()));
        handle_receipt(&state, "peer-b".to_string(), "dm-ack".to_string()).await;
        handle_receipt(&state, "peer-b".to_string(), "bc-ack".to_string()).await;
        let s = state.lock().await;
        assert!(s.dm_receipts.contains_key("dm-ack"));
        assert!(!s.dm_receipts.contains_key("bc-ack"));
    });

    let conn = &mut p2p_app::db::sqlite_connect().unwrap();
    let mut kind_for = |msg_id: &str| {
        p2p_app::generated::schema::message_receipts::table
            .filter(p2p_app::generated::schema::message_receipts::msg_id.eq(msg_id))
            .select(p2p_app::generated::schema::message_receipts::kind)
            .load::<i32>(conn)
            .unwrap()
    };
    assert_eq!(kind_for("dm-ack"), vec![1]);
    assert_eq!(kind_for("bc-ack"), vec![0]);
    p2p_app::db::reset_db_url();
}

// ── apply_receipt_to_state ───────────────────────────────────────────────

#[test]
fn test_apply_receipt_to_state_dm() {
    let mut state = test_app_state();
    apply_receipt_to_state(&mut state, "dm-1", "peer-a", 100.0, true);
    assert_eq!(
        state.dm_receipts.get("dm-1"),
        Some(&("peer-a".to_string(), 100.0))
    );
    // Also stored as broadcast receipt
    assert_eq!(
        state.broadcast_receipts.get("dm-1").unwrap().get("peer-a"),
        Some(&100.0)
    );
}

#[test]
fn test_apply_receipt_to_state_broadcast() {
    let mut state = test_app_state();
    apply_receipt_to_state(&mut state, "b-1", "peer-b", 200.0, false);
    assert_eq!(state.dm_receipts.len(), 0);
    assert_eq!(
        state.broadcast_receipts.get("b-1").unwrap().get("peer-b"),
        Some(&200.0)
    );
}

#[test]
fn test_apply_receipt_to_state_multiple_peers() {
    let mut state = test_app_state();
    apply_receipt_to_state(&mut state, "b-1", "pa", 10.0, false);
    apply_receipt_to_state(&mut state, "b-1", "pb", 20.0, false);
    assert_eq!(state.broadcast_receipts.get("b-1").unwrap().len(), 2);
}

// ── apply_peer_connected_count ───────────────────────────────────────────

#[test]
fn test_apply_peer_connected_count_increments() {
    let mut state = test_app_state();
    assert_eq!(apply_peer_connected_count(&mut state), 1);
    assert_eq!(apply_peer_connected_count(&mut state), 2);
    assert_eq!(state.concurrent_peers, 2);
}

// ── apply_peer_disconnected_count ────────────────────────────────────────

#[test]
fn test_apply_peer_disconnected_count_decrements() {
    let mut state = test_app_state();
    state.concurrent_peers = 3;
    assert_eq!(apply_peer_disconnected_count(&mut state), 2);
    assert_eq!(state.concurrent_peers, 2);
}

#[test]
fn test_apply_peer_disconnected_count_saturates_at_zero() {
    let mut state = test_app_state();
    assert_eq!(apply_peer_disconnected_count(&mut state), 0);
}

// ── add_peer_to_state_list ───────────────────────────────────────────────

#[test]
fn test_add_peer_to_state_list_appends_and_sorts() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "old".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    add_peer_to_state_list(
        &mut state,
        "new",
        "2024-06-01 12:00:00",
        "2024-06-01 12:00:00",
    );
    assert_eq!(state.peers.len(), 2);
    // The newest contact resolves to the top of the Contacts view (the live
    // peer deque no longer reorders in place — the view sorts the derived
    // contact rows through `sort_canonical_rows`).
    assert_eq!(state.contacts[0].contact_id, "new"); // newest first
}

#[test]
fn test_add_peer_to_state_list_skips_local_peer() {
    let mut state = test_app_state();
    let local = state.local_peer_id.clone();
    add_peer_to_state_list(
        &mut state,
        &local,
        "2024-06-01 12:00:00",
        "2024-06-01 12:00:00",
    );
    assert!(
        state.peers.is_empty(),
        "this install's own device is not a roster row"
    );
}

// ── notification focus ────────────────────────────────────────────────

/// A notification for the visible broadcast chat is suppressed, while a DM
/// arriving at the same moment still reaches the render queue. This exercises
/// the TUI half of the canonical focus-key rule (`conversation_key_for_tab`).
#[test]
fn test_queue_notification_suppresses_only_the_active_broadcast_chat() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    p2p_app::notifications::set_settings(true, true).unwrap();

    let mut state = test_app_state();
    queue_notification(&mut state, "broadcast", "", Some("Alice"), "in chat", None);
    assert_eq!(state.pending_notifications.len(), 0);

    queue_notification(
        &mut state,
        "dm",
        "peer-42",
        Some("Alice"),
        "elsewhere",
        None,
    );
    assert_eq!(state.pending_notifications.len(), 1);
    assert_eq!(
        state.pending_notifications[0].conversation_key,
        "dm:peer-42"
    );
    assert_eq!(state.pending_notifications[0].body, "elsewhere");

    p2p_app::db::reset_db_url();
}

/// A dynamic DM tab owns the `dm:<peer>` focus key only while it is active.
#[test]
fn test_queue_notification_follows_the_active_dm_tab() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    p2p_app::notifications::set_settings(true, true).unwrap();

    let mut state = test_app_state();
    let dm_tab = state.dynamic_tabs.add_dm_tab("peer-42".to_string());
    state.switch_to_tab(dm_tab);

    queue_notification(&mut state, "dm", "peer-42", Some("Alice"), "in dm", None);
    assert_eq!(state.pending_notifications.len(), 0);

    queue_notification(
        &mut state,
        "broadcast",
        "",
        Some("Alice"),
        "other chat",
        None,
    );
    assert_eq!(state.pending_notifications.len(), 1);
    assert_eq!(state.pending_notifications[0].conversation_key, "broadcast");

    p2p_app::db::reset_db_url();
}

// ── handle_incoming_message ───────────────────────────────────────────

#[test]
fn test_handle_incoming_broadcast_adds_message() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello all".to_string(),
                peer_id: "peer-1".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("m1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(state.messages.len(), 1);
        assert!(state.messages[0].text.contains("hello all"));
        assert_eq!(state.message_ids[0], Some("m1".to_string()));
    });
    p2p_app::db::reset_db_url();
}

/// An incoming message refreshes `state.peers` last-seen, but the Contacts rows
/// are a separate derived view. The handler must rebuild/re-sort them so the
/// Contacts tab shows the fresh activity immediately (Flutter does the
/// equivalent `getPeersWithStats` refresh on every message event).
#[test]
fn test_handle_incoming_message_refreshes_contacts_last_seen() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "alice".to_string(),
        first_seen: "2019-01-01 12:00:00".to_string(),
        last_seen: "2020-01-01 12:00:00".to_string(),
    });
    state.peers.push_back(PeerRecord {
        peer_id: "bob".to_string(),
        first_seen: "2019-01-01 12:00:00".to_string(),
        last_seen: "2020-01-02 12:00:00".to_string(),
    });
    state.resort_peers();
    // Default Contacts sort is last-seen descending: bob leads.
    assert_eq!(state.contacts[0].contact_id, "bob");

    handle_incoming_message(
        &mut state,
        p2p_app::MessageEvent {
            content: "fresh".to_string(),
            peer_id: "alice".to_string(),
            latency: None,
            nickname: None,
            msg_id: Some("fresh-1".to_string()),
            attachment: None,
            reply_to: None,
            encrypted: false,
        },
        false,
    );

    // alice's last-seen is now "today", ahead of bob's fixed 2020 timestamp.
    assert_eq!(state.contacts[0].contact_id, "alice");
    assert_ne!(state.contacts[0].last_seen, "2020-01-01 12:00:00");
    assert_eq!(
        state.contacts[0].last_seen, state.peers[0].last_seen,
        "Contacts row must mirror the refreshed peer record"
    );
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_dm_adds_message_and_tab() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let dm_count_before = state.dynamic_tabs.dm_tab_count();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "secret dm".to_string(),
                peer_id: "peer-dm".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("dm1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            true,
        );
        assert!(state.dm_messages.contains_key("peer-dm"));
        assert!(state.dm_messages["peer-dm"][0].contains("secret dm"));
        assert_eq!(state.dm_message_ids["peer-dm"][0], Some("dm1".to_string()));
        assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before + 1);
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_dm_clears_typing_indicator() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.receive_typing("peer-dm-typing", true);
        assert!(state.typing_peers.contains_key("peer-dm-typing"));

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello".to_string(),
                peer_id: "peer-dm-typing".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("dm-typing-1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            true,
        );

        assert!(!state.typing_peers.contains_key("peer-dm-typing"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_broadcast_does_not_clear_dm_typing_indicator() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.receive_typing("peer-bc-typing", true);
        assert!(state.typing_peers.contains_key("peer-bc-typing"));

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello".to_string(),
                peer_id: "peer-bc-typing".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("bc-typing-1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );

        assert!(state.typing_peers.contains_key("peer-bc-typing"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_broadcast_does_not_clear_dm_typing_indicator() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.receive_typing("peer-bc-typing", true);
        assert!(state.typing_peers.contains_key("peer-bc-typing"));

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello".to_string(),
                peer_id: "peer-bc-typing".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("bc-typing-1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );

        assert!(state.typing_peers.contains_key("peer-bc-typing"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_dm_with_attachment_clears_typing_indicator() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.receive_typing("peer-dm-attach", true);
        assert!(state.typing_peers.contains_key("peer-dm-attach"));

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: String::new(),
                peer_id: "peer-dm-attach".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("dm-attach-1".to_string()),
                attachment: Some(p2p_app::files::MessageAttachment {
                    file_id: "deadbeef".to_string(),
                    name: "notes.txt".to_string(),
                    size: 12,
                    mime: Some("text/plain".to_string()),
                }),
                reply_to: None,
                encrypted: false,
            },
            true,
        );

        assert!(!state.typing_peers.contains_key("peer-dm-attach"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_arm_edit_prompt_without_sent_message_shows_notice() {
    let mut state = test_app_state();
    let tab = p2p_app::tui_tabs::TabContent::Chat;

    crate::tui::message_actions::arm_edit_prompt(&mut state, &tab);

    assert_eq!(
        state.popup.as_deref(),
        Some(p2p_app::fmt::no_sent_message_to_edit_notice())
    );
}

#[test]
fn test_confirm_edit_message_rejects_empty_body() {
    let mut state = test_app_state();
    state.editing_message = Some(crate::tui::state::EditMessagePrompt {
        message_id: 1,
        is_group: false,
        tab_content: p2p_app::tui_tabs::TabContent::Chat,
    });
    state.chat_input = ratatui_textarea::TextArea::default();
    state.chat_input.insert_str("   ");
    state.input_mode = p2p_app::InputMode::EditingMessage;

    crate::tui::message_actions::confirm_edit_message(&mut state);

    assert!(state.editing_message.is_some());
    assert!(matches!(
        state.input_mode,
        p2p_app::InputMode::EditingMessage
    ));
    assert_eq!(
        state.popup.as_deref(),
        Some(p2p_app::fmt::message_body_empty_notice())
    );
}

#[test]
fn test_handle_incoming_empty_content_with_nickname_returns_early() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: String::new(),
                peer_id: "peer-2".to_string(),
                latency: None,
                nickname: Some("Nickname".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        // Should NOT add a message (empty content + nickname is just a nick update)
        assert_eq!(state.messages.len(), 0);
        // But should update received_nicknames
        assert_eq!(
            state.received_nicknames.get("peer-2"),
            Some(&"Nickname".to_string())
        );
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-2").unwrap(),
            Some("Nickname".to_string())
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_sets_received_nickname() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello".to_string(),
                peer_id: "peer-3".to_string(),
                latency: None,
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(
            state.received_nicknames.get("peer-3"),
            Some(&"Alice".to_string())
        );
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-3").unwrap(),
            Some("Alice".to_string())
        );
        // Message should still be added
        assert_eq!(state.messages.len(), 1);
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_updates_received_nickname_across_messages() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "first".to_string(),
                peer_id: "peer-nick".to_string(),
                latency: None,
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "second".to_string(),
                peer_id: "peer-nick".to_string(),
                latency: None,
                nickname: Some("Bob".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(
            state.received_nicknames.get("peer-nick"),
            Some(&"Bob".to_string())
        );
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-nick").unwrap(),
            Some("Bob".to_string())
        );
        assert_eq!(state.messages.len(), 2);
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_nickname_only_then_message_flow() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: String::new(),
                peer_id: "peer-flow".to_string(),
                latency: None,
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(state.messages.len(), 0);
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-flow").unwrap(),
            Some("Alice".to_string())
        );

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello after nick".to_string(),
                peer_id: "peer-flow".to_string(),
                latency: None,
                nickname: None,
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(state.messages.len(), 1);
        assert_eq!(
            state.received_nicknames.get("peer-flow"),
            Some(&"Alice".to_string())
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_nickname_only_then_dm_message_flow() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: String::new(),
                peer_id: "peer-dm-flow".to_string(),
                latency: None,
                nickname: Some("Alice".to_string()),
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            true,
        );
        assert_eq!(state.messages.len(), 0);
        assert!(
            !state.dm_messages.contains_key("peer-dm-flow"),
            "nickname-only DM should not create a DM message row"
        );
        assert_eq!(
            p2p_app::get_peer_received_nickname("peer-dm-flow").unwrap(),
            Some("Alice".to_string())
        );

        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hello dm after nick".to_string(),
                peer_id: "peer-dm-flow".to_string(),
                latency: None,
                nickname: None,
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            true,
        );
        assert_eq!(state.dm_messages["peer-dm-flow"].len(), 1);
        assert!(
            state.dm_messages["peer-dm-flow"][0].contains("hello dm after nick"),
            "DM message should contain content: {:?}",
            state.dm_messages["peer-dm-flow"][0]
        );
        assert_eq!(
            state.received_nicknames.get("peer-dm-flow"),
            Some(&"Alice".to_string())
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_broadcast_with_latency() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "ping".to_string(),
                peer_id: "peer-4".to_string(),
                latency: Some("42ms".to_string()),
                nickname: None,
                msg_id: None,
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            false,
        );
        assert_eq!(state.messages.len(), 1);
        assert!(state.messages[0].text.contains("42ms"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_incoming_dm_with_nickname_and_latency() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state
            .local_nicknames
            .insert("peer-5".to_string(), "Bob".to_string());
        handle_incoming_message(
            &mut state,
            p2p_app::MessageEvent {
                content: "hey".to_string(),
                peer_id: "peer-5".to_string(),
                latency: Some("5ms".to_string()),
                nickname: Some("Bob".to_string()),
                msg_id: Some("dm-5".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            },
            true,
        );
        assert!(state.dm_messages.contains_key("peer-5"));
        assert!(state.dm_messages["peer-5"][0].contains("hey"));
        assert!(state.dm_messages["peer-5"][0].contains("5ms"));
        assert_eq!(state.dm_message_ids["peer-5"][0], Some("dm-5".to_string()));
    });
    p2p_app::db::reset_db_url();
}

// ── process_swarm_event ───────────────────────────────────────────────

#[test]
fn test_process_swarm_event_broadcast_adds_message() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::BroadcastMessage(MessageEvent {
                content: "hello".to_string(),
                peer_id: "p1".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("m1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            }),
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert_eq!(s.messages.len(), 1);
        assert!(s.messages[0].text.contains("hello"));
        assert_eq!(s.message_ids[0], Some("m1".to_string()));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_device_binding_received_sets_popup() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::DeviceBindingReceived {
                user_id: "12D3KooWUserBoundToThisDevice".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert_eq!(
            s.popup.as_deref(),
            Some("This device was bound into user ice")
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_friend_request_resolved_sets_popup() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::FriendRequestResolved {
                request_id: "req-1".to_string(),
                peer_id: "peer-1".to_string(),
                display_label: Some("Alice".to_string()),
                accepted: true,
                notice: "Alice accepted".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert_eq!(s.popup.as_deref(), Some("Alice accepted"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_friend_request_resolved_clears_prompt() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);
        {
            let mut s = state.lock().await;
            s.enqueue_friend_request(
                "req-1".to_string(),
                "peer-1".to_string(),
                Some("Alice".to_string()),
                "Alice wants to connect".to_string(),
            );
            assert!(s.friend_request_prompt.is_some());
        }

        process_swarm_event(
            SwarmEvent::FriendRequestResolved {
                request_id: "req-1".to_string(),
                peer_id: "peer-1".to_string(),
                display_label: Some("Alice".to_string()),
                accepted: false,
                notice: "Declined Alice".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert!(s.friend_request_prompt.is_none());
        assert_eq!(s.popup.as_deref(), Some("Declined Alice"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_friend_request_accepted_refreshes_state() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);
        {
            let mut s = state.lock().await;
            s.enqueue_friend_request(
                "req-2".to_string(),
                "peer-accepted".to_string(),
                Some("Bob".to_string()),
                "Bob wants to connect".to_string(),
            );
        }

        process_swarm_event(
            SwarmEvent::FriendRequestResolved {
                request_id: "req-2".to_string(),
                peer_id: "peer-accepted".to_string(),
                display_label: Some("Bob".to_string()),
                accepted: true,
                notice: "Accepted Bob".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert!(s.friend_request_prompt.is_none());
        assert_eq!(s.popup.as_deref(), Some("Accepted Bob"));
        assert!(s.peers.iter().any(|p| p.peer_id == "peer-accepted"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_friend_request_incoming_enqueues_prompt() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::FriendRequestIncoming {
                request_id: "req-1".to_string(),
                peer_id: "peer-1".to_string(),
                display_label: Some("Alice".to_string()),
                user_id: Some("user-1".to_string()),
                notice: "Alice wants to connect".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        let prompt = s.friend_request_prompt.as_ref().expect("prompt enqueued");
        assert_eq!(prompt.request_id, "req-1");
        assert_eq!(prompt.peer_id, "peer-1");
        assert_eq!(prompt.display_label.as_deref(), Some("Alice"));
        assert_eq!(prompt.notice, "Alice wants to connect");
    });
}

#[test]
fn test_process_swarm_event_friend_request_incoming_dedupes_request_id() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);
        let ev = || SwarmEvent::FriendRequestIncoming {
            request_id: "req-1".to_string(),
            peer_id: "peer-1".to_string(),
            display_label: Some("Alice".to_string()),
            user_id: Some("user-1".to_string()),
            notice: "Alice wants to connect".to_string(),
        };

        process_swarm_event(ev(), &state, &swarm_cmd_tx).await;
        process_swarm_event(ev(), &state, &swarm_cmd_tx).await;

        let s = state.lock().await;
        assert!(s.friend_request_prompt.is_some());
        assert!(s.friend_request_queue.is_empty());
    });
}

#[test]
fn test_process_swarm_event_group_invite_surfaces_db_error() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    // Point DB at a directory so open fails deterministically.
    p2p_app::db::set_db_url(_dir.path().to_str().unwrap());

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(8);

        process_swarm_event(
            SwarmEvent::GroupInvite {
                group_id: "group-bad".to_string(),
                inviter_peer: "peer-1".to_string(),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        let popup = s.popup.as_deref().unwrap_or_default();
        assert!(popup.contains("Failed to accept group invite"));
        assert!(swarm_cmd_rx.try_recv().is_err(), "no subscribe on failure");
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_dm_adds_message() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::DirectMessage(MessageEvent {
                content: "secret".to_string(),
                peer_id: "p2".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("dm1".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            }),
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert!(s.dm_messages.contains_key("p2"));
        assert_eq!(s.dm_message_ids["p2"][0], Some("dm1".to_string()));
    });
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_process_swarm_event_peer_disconnected_decrements() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let disconnected_at = 1_700_000_000.0;
    {
        let mut s = state.lock().await;
        s.concurrent_peers = 3;
    }

    process_swarm_event(
        SwarmEvent::PeerDisconnected {
            peer_id: "peer-x".to_string(),
            at: disconnected_at,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.concurrent_peers, 2);
    assert_eq!(
        s.connected.last_disconnection(),
        Some(("peer-x", disconnected_at))
    );
}

#[tokio::test]
async fn test_process_swarm_event_typing_start_and_stop() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    process_swarm_event(
        SwarmEvent::Typing {
            peer_id: "peer-t".to_string(),
            is_typing: true,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert!(state.lock().await.typing_peers.contains_key("peer-t"));

    process_swarm_event(
        SwarmEvent::Typing {
            peer_id: "peer-t".to_string(),
            is_typing: false,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert!(!state.lock().await.typing_peers.contains_key("peer-t"));
}

#[tokio::test]
async fn test_process_swarm_event_typing_is_tracked_per_peer() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    process_swarm_event(
        SwarmEvent::Typing {
            peer_id: "peer-a".to_string(),
            is_typing: true,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;
    process_swarm_event(
        SwarmEvent::Typing {
            peer_id: "peer-b".to_string(),
            is_typing: true,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.typing_peers.contains_key("peer-a"));
    assert!(s.typing_peers.contains_key("peer-b"));
    drop(s);

    process_swarm_event(
        SwarmEvent::Typing {
            peer_id: "peer-a".to_string(),
            is_typing: false,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.typing_peers.contains_key("peer-a"));
    assert!(s.typing_peers.contains_key("peer-b"));
}

#[tokio::test]
async fn test_process_swarm_event_peer_disconnected_clears_only_that_peer_typing() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.concurrent_peers = 2;
        s.typing_peers
            .insert("peer-a".to_string(), std::time::Instant::now());
        s.typing_peers
            .insert("peer-b".to_string(), std::time::Instant::now());
    }

    process_swarm_event(
        SwarmEvent::PeerDisconnected {
            peer_id: "peer-a".to_string(),
            at: 1_700_000_000.0,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.typing_peers.contains_key("peer-a"));
    assert!(s.typing_peers.contains_key("peer-b"));
}

#[tokio::test]
async fn test_process_swarm_event_peer_disconnected_clears_typing_indicator() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.concurrent_peers = 1;
        s.typing_peers
            .insert("peer-x".to_string(), std::time::Instant::now());
    }

    process_swarm_event(
        SwarmEvent::PeerDisconnected {
            peer_id: "peer-x".to_string(),
            at: 1_700_000_000.0,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.typing_peers.contains_key("peer-x"));
}

#[tokio::test]
async fn test_peer_lookup_failure_reopens_prompt_with_submitted_id() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.arm_peer_lookup("12D3KooWsubmitted".to_string());
    }

    process_swarm_event(
        SwarmEvent::PeerLookupResult {
            peer_id: "12D3KooWsubmitted".to_string(),
            addresses: Vec::new(),
            error: Some("timed out".to_string()),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.is_looking_up_peer());
    assert_eq!(s.chat_input.lines().join("\n"), "12D3KooWsubmitted");
    assert!(s.pending_peer_lookup.is_none());
    assert_eq!(
        s.popup.as_deref(),
        Some("Peer lookup failed for 12D3KooWsubmitted: timed out")
    );
}

#[tokio::test]
async fn test_peer_lookup_success_closes_prompt_with_canonical_notice() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.arm_peer_lookup("12D3KooWpeer".to_string());
    }
    let address = "/ip4/1.2.3.4/tcp/4001/p2p/12D3KooWpeer".to_string();

    process_swarm_event(
        SwarmEvent::PeerLookupResult {
            peer_id: "12D3KooWpeer".to_string(),
            addresses: vec![address.clone()],
            error: None,
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_looking_up_peer());
    assert!(s.pending_peer_lookup.is_none());
    let expected = format!("Found 12D3KooWpeer at 1 address(es); dialing {address}");
    assert_eq!(s.popup.as_deref(), Some(expected.as_str()));
}

#[tokio::test]
async fn test_stale_peer_lookup_result_does_not_reopen_prompt_or_clobber_popup() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.popup = Some("unrelated notice".to_string());
    }

    process_swarm_event(
        SwarmEvent::PeerLookupResult {
            peer_id: "12D3KooWlate".to_string(),
            addresses: Vec::new(),
            error: Some("timed out".to_string()),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_looking_up_peer());
    assert!(s.pending_peer_lookup.is_none());
    assert_eq!(s.popup.as_deref(), Some("unrelated notice"));
}

#[tokio::test]
async fn test_foreign_peer_lookup_result_leaves_pending_query_armed() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.arm_peer_lookup("12D3KooWcurrent".to_string());
    }

    process_swarm_event(
        SwarmEvent::PeerLookupResult {
            peer_id: "12D3KooWother".to_string(),
            addresses: Vec::new(),
            error: Some("timed out".to_string()),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(!s.is_looking_up_peer());
    assert_eq!(s.pending_peer_lookup.as_deref(), Some("12D3KooWcurrent"));
    assert!(s.popup.is_none());
}

#[tokio::test]
async fn test_friend_request_incoming_preserves_rust_notice_in_prompt() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    let notice =
        "Friend request from Alice (eer) \u{2014} claimed account 12D3KooWaccount (unverified)";

    process_swarm_event(
        SwarmEvent::FriendRequestIncoming {
            request_id: "req-notice".to_string(),
            peer_id: "12D3Koooprompt-peer".to_string(),
            display_label: Some("Alice".to_string()),
            user_id: Some("12D3KooWaccount".to_string()),
            notice: notice.to_string(),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    let prompt = s
        .friend_request_prompt
        .as_ref()
        .expect("friend request prompt");
    assert_eq!(prompt.request_id, "req-notice");
    assert_eq!(prompt.notice, notice);
}

#[tokio::test]
async fn test_friend_request_incoming_queues_behind_active_prompts() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.device_binding_prompt = Some(crate::tui::state::DeviceBindingPrompt {
            peer_id: "12D3KooWbinding".to_string(),
            device_pubkey: vec![1, 2, 3],
        });
    }

    process_swarm_event(
        SwarmEvent::FriendRequestIncoming {
            request_id: "req-queued".to_string(),
            peer_id: "12D3KooWfriend".to_string(),
            display_label: Some("Alice".to_string()),
            user_id: None,
            notice: "Friend request from Alice".to_string(),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    {
        let s = state.lock().await;
        assert!(
            s.friend_request_prompt.is_none(),
            "device-binding prompt keeps precedence"
        );
        assert_eq!(s.friend_request_queue.len(), 1);
        assert_eq!(s.friend_request_queue[0].request_id, "req-queued");
    }

    {
        let mut s = state.lock().await;
        crate::tui::peer_trust_actions::decline_device_binding_prompt(&mut s);
    }

    let s = state.lock().await;
    let prompt = s
        .friend_request_prompt
        .as_ref()
        .expect("queued friend request promoted after device-binding dismissal");
    assert_eq!(prompt.request_id, "req-queued");
    assert!(s.friend_request_queue.is_empty());
}

#[tokio::test]
async fn test_friend_request_resolved_clears_matching_prompt_and_promotes_queue() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    {
        let mut s = state.lock().await;
        s.enqueue_friend_request(
            "req-active".to_string(),
            "12D3KooWactive".to_string(),
            Some("Alice".to_string()),
            "Friend request from Alice".to_string(),
        );
        s.enqueue_friend_request(
            "req-queued".to_string(),
            "12D3KooWqueued".to_string(),
            Some("Bob".to_string()),
            "Friend request from Bob".to_string(),
        );
    }

    process_swarm_event(
        SwarmEvent::FriendRequestResolved {
            request_id: "req-active".to_string(),
            peer_id: "12D3KooWactive".to_string(),
            display_label: Some("Alice".to_string()),
            accepted: false,
            notice: "Friend request declined".to_string(),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    let prompt = s
        .friend_request_prompt
        .as_ref()
        .expect("queued request promoted after active prompt resolved");
    assert_eq!(prompt.request_id, "req-queued");
    assert!(s.friend_request_queue.is_empty());
    assert_eq!(s.popup.as_deref(), Some("Friend request declined"));
}

#[test]
fn test_process_swarm_event_share_peer_selection_clamps() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("share-peer-selection.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(8);
        state.lock().await.share_peer_selection = usize::MAX;

        process_swarm_event(
            SwarmEvent::PeerConnected("peer-b".to_string()),
            &state,
            &swarm_cmd_tx,
        )
        .await;
        {
            let s = state.lock().await;
            assert_eq!(s.share_peer_selection, 0);
            assert_eq!(s.selected_share_peer_id().as_deref(), Some("peer-b"));
        }

        process_swarm_event(
            SwarmEvent::PeerConnected("peer-a".to_string()),
            &state,
            &swarm_cmd_tx,
        )
        .await;
        process_swarm_event(
            SwarmEvent::PeerDisconnected {
                peer_id: "peer-a".to_string(),
                at: 1.0,
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;
        {
            let s = state.lock().await;
            assert_eq!(s.share_peer_selection, 0);
            assert_eq!(s.selected_share_peer_id().as_deref(), Some("peer-b"));
        }

        process_swarm_event(
            SwarmEvent::PeerDisconnected {
                peer_id: "peer-b".to_string(),
                at: 2.0,
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;
        let s = state.lock().await;
        assert_eq!(s.share_peer_ids(), Vec::<String>::new());
        assert_eq!(s.share_peer_selection, 0);
        assert!(s.selected_share_peer_id().is_none());
    });

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
fn test_process_swarm_event_receipt_stored_in_state() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _) = mpsc::channel(1);
        {
            let mut s = state.lock().await;
            s.dm_message_ids
                .insert("p1".to_string(), VecDeque::from([Some("dm-1".to_string())]));
        }

        process_swarm_event(
            SwarmEvent::Receipt {
                peer_id: "p1".to_string(),
                ack_for: "dm-1".to_string(),
                kind: p2p_app::messages::RECEIPT_KIND_DELIVERY_DM,
                received_at: Some(100.0),
            },
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert!(s.dm_receipts.contains_key("dm-1"));
        assert!(s.broadcast_receipts.contains_key("dm-1"));
    });
    p2p_app::db::reset_db_url();
}

// ── spawn_command_processor ─────────────────────────────────────────────

#[test]
fn test_command_processor_processes_swarm_events() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (input_tx, input_rx) = mpsc::channel(1);
        let (swarm_event_tx, swarm_event_rx) = mpsc::channel(1);
        let (render_tx, mut render_rx) = mpsc::channel(1);
        let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);

        let (_handle, _) = spawn_command_processor(
            state.clone(),
            input_rx,
            swarm_event_rx,
            render_tx,
            swarm_cmd_tx,
        );

        swarm_event_tx
            .send(SwarmEvent::BroadcastMessage(MessageEvent {
                content: "from loop".to_string(),
                peer_id: "p-loop".to_string(),
                latency: None,
                nickname: None,
                msg_id: Some("m-loop".to_string()),
                attachment: None,
                reply_to: None,
                encrypted: false,
            }))
            .await
            .unwrap();

        // Wait for the spawned task to process the event (signals via render_tx)
        render_rx.recv().await;

        let s = state.lock().await;
        assert_eq!(s.messages.len(), 1);
        assert!(s.messages[0].text.contains("from loop"));
        drop(s);

        // Drop senders to stop the loop
        drop(input_tx);
        drop(swarm_event_tx);
    });
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_command_processor_stops_on_input_exit() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (input_tx, input_rx) = mpsc::channel(1);
    let (_swarm_event_tx, swarm_event_rx) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);

    let (handle, _) = spawn_command_processor(
        state.clone(),
        input_rx,
        swarm_event_rx,
        render_tx,
        swarm_cmd_tx,
    );

    // Send Ctrl+Q (exit signal)
    input_tx
        .send(crate::tui::main_loop::InputEvent::Key(
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Char('q'),
                crossterm::event::KeyModifiers::CONTROL,
            ),
        ))
        .await
        .unwrap();

    // The event loop should exit and the handle should complete
    tokio::time::timeout(std::time::Duration::from_secs(1), handle)
        .await
        .expect("handle should complete within timeout")
        .unwrap();
}

// ── process_swarm_event: PeerConnected ─────────────────────────────────

#[test]
fn test_process_swarm_event_peer_connected_increments_count() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().unwrap().to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

        process_swarm_event(
            SwarmEvent::PeerConnected("new-peer".to_string()),
            &state,
            &swarm_cmd_tx,
        )
        .await;

        let s = state.lock().await;
        assert_eq!(s.concurrent_peers, 1);
        // Raw PeerConnected is transport-level (may be a random public-DHT node);
        // confirmed peers are added by the identify/discovery handlers.
        assert!(!s.peers.iter().any(|p| p.peer_id == "new-peer"));
        drop(s);

        // No DM is sent on raw connect.
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(100), swarm_cmd_rx.recv())
                .await
                .is_err(),
            "peer connect should not send a DM"
        );
    });

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

// ── process_swarm_event: ListenAddrEstablished ─────────────────────────

#[tokio::test]
async fn test_process_swarm_event_listen_addr_established() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    // Should not panic or change state
    process_swarm_event(
        SwarmEvent::ListenAddrEstablished("/ip4/0.0.0.0/tcp/9000".to_string()),
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.concurrent_peers, 0);
}

#[tokio::test]
async fn test_command_processor_breaks_on_channel_close() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (input_tx, input_rx) = mpsc::channel(1);
    let (swarm_event_tx, swarm_event_rx) = mpsc::channel(1);
    let (render_tx, _render_rx) = mpsc::channel(1);
    let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(1);

    let (handle, _) = spawn_command_processor(
        state.clone(),
        input_rx,
        swarm_event_rx,
        render_tx,
        swarm_cmd_tx,
    );

    // Drop all senders - loop should break
    drop(input_tx);
    drop(swarm_event_tx);

    tokio::time::timeout(std::time::Duration::from_secs(1), handle)
        .await
        .expect("handle should complete within timeout")
        .unwrap();
}

// ── apply_peer_discovered_state (mDNS) ─────────────────────────────────

#[cfg(feature = "mdns")]
#[test]
fn test_apply_peer_discovered_state_adds_peer() {
    let mut state = test_app_state();
    apply_peer_discovered_state(&mut state, "mdns-peer-1");
    assert_eq!(state.peers.len(), 1);
    assert_eq!(state.peers[0].peer_id, "mdns-peer-1");
}

#[cfg(feature = "mdns")]
#[test]
fn test_apply_peer_discovered_state_skips_duplicate() {
    let mut state = test_app_state();
    state.peers.push_back(PeerRecord {
        peer_id: "existing-peer".to_string(),
        first_seen: "2024-01-01 12:00:00".into(),
        last_seen: "2024-01-01 12:00:00".into(),
    });
    apply_peer_discovered_state(&mut state, "existing-peer");
    assert_eq!(state.peers.len(), 1);
}

// ── process_swarm_event: PeerDiscovered (mDNS) ─────────────────────────

#[cfg(feature = "mdns")]
#[tokio::test]
async fn test_process_swarm_event_peer_discovered_adds_peer() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    process_swarm_event(
        SwarmEvent::PeerDiscovered {
            peer_id: "mdns-discovered".to_string(),
            addresses: vec![],
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;

    let s = state.lock().await;
    assert!(s.peers.iter().any(|p| p.peer_id == "mdns-discovered"));
}

#[cfg(feature = "mdns")]
#[tokio::test]
async fn test_process_swarm_event_peer_expired() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);

    // Should not panic
    process_swarm_event(
        SwarmEvent::PeerExpired {
            peer_id: "mdns-expired".to_string(),
        },
        &state,
        &swarm_cmd_tx,
    )
    .await;
}

// ── process_swarm_event: call signaling ────────────────────────────────

async fn assert_call_session(
    state: &Arc<Mutex<AppState>>,
    expected_state: Option<p2p_app::CallState>,
) -> p2p_app::CallSession {
    let s = state.lock().await;
    expected_state.map_or_else(
        || {
            assert!(s.call_session.is_none());
            p2p_app::CallSession::default()
        },
        |state| {
            let session = s.call_session.as_ref().unwrap();
            assert_eq!(session.state, state);
            session.clone()
        },
    )
}

fn call_event(kind: CallSignalKind, call_id: &str, peer_id: &str) -> SwarmEvent {
    let call_id = call_id.to_string();
    let peer_id = peer_id.to_string();
    match kind {
        CallSignalKind::Invite => SwarmEvent::CallInvite { call_id, peer_id },
        CallSignalKind::Accept => SwarmEvent::CallAccepted { call_id, peer_id },
        CallSignalKind::Reject => SwarmEvent::CallRejected { call_id, peer_id },
        CallSignalKind::End => SwarmEvent::CallEnded { call_id, peer_id },
    }
}

#[tokio::test]
async fn test_call_invite_adopts_ringing_session() {
    let state = Arc::new(Mutex::new(test_app_state()));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Invite, "call-1", "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    let session = assert_call_session(&state, Some(p2p_app::CallState::Ringing)).await;
    assert_eq!(session.call_id, "call-1");
    assert_eq!(session.peer_id, "bob-d1");
}

#[tokio::test]
async fn test_call_invite_while_on_live_call_sends_reject_and_keeps_first() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::incoming("live-call", "alice-d1"));
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Invite, "other-call", "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    // A silent ignore would leave the second caller ringing forever; the TUI
    // must actively decline it (parity with Flutter's _handleCallInvite).
    match swarm_cmd_rx.try_recv() {
        Ok(SwarmCommand::SendCallSignal { peer_id, signal }) => {
            assert_eq!(peer_id, "bob-d1");
            assert_eq!(signal.kind, CallSignalKind::Reject);
            assert_eq!(signal.call_id, "other-call");
        }
        other => panic!("expected a reject signal, got {other:?}"),
    }
    let session = assert_call_session(&state, Some(p2p_app::CallState::Ringing)).await;
    assert_eq!(session.call_id, "live-call", "first call wins");
}

#[tokio::test]
async fn test_call_invite_retransmit_of_active_call_is_not_rejected() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::incoming("live-call", "alice-d1"));
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Invite, "live-call", "alice-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    // Rejecting our own live call would hang up on ourselves and desync both
    // sides. A retransmit of the active id is swallowed with no signal sent.
    assert!(
        swarm_cmd_rx.try_recv().is_err(),
        "a retransmit of the active call must not be rejected"
    );
    let session = assert_call_session(&state, Some(p2p_app::CallState::Ringing)).await;
    assert_eq!(session.call_id, "live-call");
    assert_eq!(session.peer_id, "alice-d1");
}

#[tokio::test]
async fn test_call_invite_adopted_after_settled_session() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession {
        call_id: "ended-call".to_string(),
        peer_id: "alice-d1".to_string(),
        state: p2p_app::CallState::Ended,
    });
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Invite, "fresh-call", "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    let session = assert_call_session(&state, Some(p2p_app::CallState::Ringing)).await;
    assert_eq!(session.call_id, "fresh-call");
}

#[tokio::test]
async fn test_call_accept_upgrades_outgoing_to_incall() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::outgoing("bob-d1"));
    let call_id = app.call_session.as_ref().unwrap().call_id.clone();
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Accept, &call_id, "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert_call_session(&state, Some(p2p_app::CallState::InCall)).await;
}

#[tokio::test]
async fn test_call_accept_ignores_foreign_call_id() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::outgoing("bob-d1"));
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Accept, "wrong-call", "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert_call_session(&state, Some(p2p_app::CallState::Calling)).await;
}

#[tokio::test]
async fn test_call_reject_clears_session() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::outgoing("bob-d1"));
    let call_id = app.call_session.as_ref().unwrap().call_id.clone();
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::Reject, &call_id, "bob-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert_call_session(&state, None).await;
}

#[tokio::test]
async fn test_call_end_clears_session() {
    let mut app = test_app_state();
    app.call_session = Some(p2p_app::CallSession::incoming("in-call", "alice-d1"));
    let state = Arc::new(Mutex::new(app));
    let (swarm_cmd_tx, _) = mpsc::channel(1);
    process_swarm_event(
        call_event(CallSignalKind::End, "in-call", "alice-d1"),
        &state,
        &swarm_cmd_tx,
    )
    .await;
    assert_call_session(&state, None).await;
}

// ── handle_group_invite ───────────────────────────────────────────────

#[test]
fn test_handle_group_invite_materializes_group_and_subscribes() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(8);

        handle_group_invite(
            &state,
            &swarm_cmd_tx,
            "group-abc".to_string(),
            "peer-1".to_string(),
        )
        .await;

        // An invite only carries the id, so the groups row is materialized
        // with the id as its display name (it must show up in the Groups tab).
        let group = p2p_app::groups::find_group("group-abc")
            .unwrap()
            .expect("invited group is materialized");
        assert_eq!(group.group_id, "group-abc");
        assert_eq!(group.display_name, "group-abc");
        // ...the local peer is recorded as a member...
        assert_eq!(
            p2p_app::groups::get_group_member_count("group-abc").unwrap(),
            1
        );
        // ...the Groups tab's cached rows refresh immediately; otherwise the
        // invited group stays invisible until a message or manual refresh.
        {
            let s = state.lock().await;
            let summary = s
                .group_summaries
                .iter()
                .find(|row| row.group.group_id == "group-abc")
                .expect("invited group is in the Groups tab");
            assert_eq!(summary.group.display_name, "group-abc");
            assert_eq!(summary.member_count, 1);
        }
        // ...and we subscribed: the swarm only delivers subscribed topics.
        match swarm_cmd_rx.try_recv() {
            Ok(SwarmCommand::SubscribeGroup { group_id }) => assert_eq!(group_id, "group-abc"),
            other => panic!("expected SubscribeGroup, got {other:?}"),
        }
        let s = state.lock().await;
        assert_eq!(s.popup.as_deref(), Some("Joined group: group-abc"));
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_group_invite_surfaces_db_error() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    // Point DB at a directory so open fails deterministically.
    p2p_app::db::set_db_url(_dir.path().to_str().unwrap());

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(8);

        handle_group_invite(
            &state,
            &swarm_cmd_tx,
            "group-bad".to_string(),
            "peer-1".to_string(),
        )
        .await;

        let s = state.lock().await;
        let popup = s.popup.as_deref().unwrap_or_default();
        assert!(popup.contains("Failed to accept group invite"));
        assert!(swarm_cmd_rx.try_recv().is_err(), "no subscribe on failure");
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_group_invite_surfaces_subscribe_failure() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
        drop(swarm_cmd_rx); // force subscribe send failure

        handle_group_invite(
            &state,
            &swarm_cmd_tx,
            "group-sub-fail".to_string(),
            "peer-1".to_string(),
        )
        .await;

        let s = state.lock().await;
        let popup = s.popup.as_deref().unwrap_or_default();
        assert_eq!(
            popup,
            p2p_app::fmt::group_invite_failed_notice(
                "failed to subscribe group (node not running)"
            )
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_handle_group_invite_keeps_an_existing_group_name() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = tempfile::TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        // A group we already joined by name (canonical display name known).
        let created = p2p_app::groups::create_public_group("Team Rocket").unwrap();
        let state = Arc::new(Mutex::new(test_app_state()));
        let (swarm_cmd_tx, _swarm_cmd_rx) = mpsc::channel(8);

        handle_group_invite(
            &state,
            &swarm_cmd_tx,
            created.group_id.clone(),
            "peer-1".to_string(),
        )
        .await;

        // Materializing is idempotent: the canonical name survives, and the
        // membership insert does not duplicate the row.
        let group = p2p_app::groups::find_group(&created.group_id)
            .unwrap()
            .expect("group still there");
        assert_eq!(group.display_name, "Team Rocket");
        assert_eq!(
            p2p_app::groups::get_group_member_count(&created.group_id).unwrap(),
            1
        );
        // The cached Groups row keeps the canonical name and current count.
        {
            let s = state.lock().await;
            let summary = s
                .group_summaries
                .iter()
                .find(|row| row.group.group_id == created.group_id)
                .expect("invited group is in the Groups tab");
            assert_eq!(summary.group.display_name, "Team Rocket");
            assert_eq!(summary.member_count, 1);
            assert_eq!(s.popup.as_deref(), Some("Joined group: Team Rocket"));
        }
    });
    p2p_app::db::reset_db_url();
}

// ── share-event notices on the read-only Shares tab ──────────────────────

fn share_offer() -> p2p_app::shares::ShareOffer {
    p2p_app::shares::ShareOffer {
        share_id: "share-1".to_string(),
        name: "Holiday photos".to_string(),
        kind: p2p_app::shares::ShareKind::Private,
        revision: 7,
        public_write: false,
        owner_user_id: None,
    }
}

#[test]
fn test_share_event_notice_offered() {
    let ev = SwarmEvent::ShareOffered {
        peer_id: "peer-offer".to_string(),
        offer: share_offer(),
    };
    let notice = p2p_app::shares::event_notice(&ev);
    assert!(notice.contains("Holiday photos"), "got: {notice}");
    assert!(notice.contains("share-1"), "got: {notice}");
    assert!(notice.contains("peer-offer"), "got: {notice}");
    assert!(notice.contains("rev 7"), "got: {notice}");
}

#[test]
fn test_share_event_notice_updated() {
    let ev = SwarmEvent::ShareUpdated {
        peer_id: "peer-update".to_string(),
        share_id: "share-2".to_string(),
        revision: 9,
        written: 3,
        removed: 1,
    };
    let notice = p2p_app::shares::event_notice(&ev);
    assert!(notice.contains("share-2"), "got: {notice}");
    assert!(notice.contains("rev 9"), "got: {notice}");
    assert!(notice.contains("peer-update"), "got: {notice}");
    assert!(notice.contains("3 written"), "got: {notice}");
    assert!(notice.contains("1 removed"), "got: {notice}");
}

#[test]
fn test_share_event_notice_rejected() {
    let ev = SwarmEvent::ShareRejected {
        peer_id: "peer-owner".to_string(),
        share_id: "share-3".to_string(),
        reason: "stale revision".to_string(),
    };
    let notice = p2p_app::shares::event_notice(&ev);
    assert!(notice.contains("share-3"), "got: {notice}");
    assert!(notice.contains("peer-owner"), "got: {notice}");
    assert!(notice.contains("stale revision"), "got: {notice}");
}

#[test]
fn test_share_event_notice_fallback_never_panics() {
    let notice = p2p_app::shares::event_notice(&SwarmEvent::PeerConnected("peer-x".to_string()));
    assert!(
        notice.starts_with("unexpected share event:"),
        "got: {notice}"
    );
}

/// Tab to the Shares pane, reload it with `r`, then receive a live share
/// event. The key path, event processor, canonical DB rows and rendered frame
/// must all agree about the same share; the event only notifies and re-reads.
#[test]
#[serial]
fn test_shares_tab_refresh_and_event_session() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init database");

    let share = p2p_app::shares::create_share(
        "Session docs",
        "owner-user",
        p2p_app::shares::ShareKind::Private,
        false,
        None,
    )
    .expect("create share");
    p2p_app::shares::set_grant(
        &share.share_id,
        "reader-user",
        p2p_app::shares::ShareMode::ReadOnly,
    )
    .expect("set grant");
    let manifest = p2p_app::shares::ShareManifest {
        share_id: share.share_id.clone(),
        name: share.name.clone(),
        revision: 4,
        entries: vec![p2p_app::shares::ShareEntry::new(
            "notes/session.md".to_string(),
            p2p_app::files::hash_bytes(b"shared notes"),
            12,
            Some("text/markdown".to_string()),
        )],
    };
    p2p_app::shares::save_manifest(&share.share_id, &manifest).expect("save manifest");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let mut session = KeySession::new(test_app_state());
        for _ in 0..5 {
            assert!(!session.press_code(KeyCode::Tab).await);
        }
        assert!(matches!(
            session
                .state
                .lock()
                .await
                .dynamic_tabs
                .tab_index_to_content(5),
            p2p_app::tui_tabs::TabContent::Shares
        ));

        assert!(!session.press_char('r').await);
        {
            let s = session.state.lock().await;
            assert_eq!(s.shares.len(), 1, "manual refresh loaded the share");
            assert_eq!(s.shares[0].share_id, share.share_id);
            assert_eq!(s.shares[0].revision, 4);
            assert_eq!(s.share_grants[&share.share_id].len(), 1);
        }
        let refreshed = session.frame_text().await;
        assert!(refreshed.contains("Session docs"), "{refreshed}");
        assert!(refreshed.contains("rev 4"), "{refreshed}");
        assert!(refreshed.contains("reader-user (readonly)"), "{refreshed}");
        assert!(refreshed.contains("notes/session.md"), "{refreshed}");
        assert!(!refreshed.contains("Last event:"), "{refreshed}");

        let tx = session.command_tx();
        process_swarm_event(
            SwarmEvent::ShareUpdated {
                peer_id: "peer-serve".to_string(),
                share_id: share.share_id.clone(),
                revision: 4,
                written: 1,
                removed: 0,
            },
            &session.state,
            &tx,
        )
        .await;

        {
            let s = session.state.lock().await;
            let notice = s.share_event_notice.as_deref().expect("share notice");
            assert_eq!(
                notice,
                format!(
                    "{} updated to rev 4 by peer-serve (1 written, 0 removed)",
                    share.share_id
                )
            );
            assert_eq!(s.shares.len(), 1, "event re-read the same canonical row");
        }
        let frame = session.frame_text().await;
        assert!(frame.contains("Last event:"), "{frame}");
        assert!(frame.contains("1 written, 0 removed"), "{frame}");
        assert!(session.drain_commands().is_empty(), "shares are read-only");
    });

    let stored = p2p_app::shares::get_share(&share.share_id)
        .expect("load share")
        .expect("share still stored");
    assert_eq!(stored.revision, 4);
    let stored_manifest =
        p2p_app::shares::load_manifest(&share.share_id).expect("load stored manifest");
    assert_eq!(stored_manifest, manifest);
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
#[serial]
fn test_share_offered_event_records_discovery_without_persisting() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init database");

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let state = Arc::new(Mutex::new(test_app_state()));
        let (tx, _rx) = mpsc::channel(1);
        process_swarm_event(
            SwarmEvent::ShareOffered {
                peer_id: "peer-offer".to_string(),
                offer: share_offer(),
            },
            &state,
            &tx,
        )
        .await;

        let s = state.lock().await;
        assert_eq!(s.discovered_shares.len(), 1);
        assert_eq!(s.discovered_shares[0].peer_id, "peer-offer");
        assert_eq!(s.discovered_shares[0].offer.share_id, "share-1");
        assert_eq!(
            s.share_event_notice.as_deref(),
            Some("Holiday photos offered by peer-offer (share-1, rev 7)")
        );
        assert!(
            s.shares.is_empty(),
            "an offer stays transient until explicitly accepted"
        );
    });

    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[tokio::test]
async fn test_handle_peer_lookup_result_success_stores_target_and_popup() {
    let mut state = test_app_state();
    state.arm_peer_lookup("12D3KooWpeer".to_string());
    let state = Arc::new(Mutex::new(state));

    handle_peer_lookup_result(
        &state,
        "12D3KooWpeer",
        &["/ip4/1.2.3.4/tcp/4001/p2p/12D3KooWpeer".to_string()],
        None,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.last_peer_lookup.as_deref(), Some("12D3KooWpeer"));
    assert!(s.pending_peer_lookup.is_none());
    assert!(
        s.popup
            .as_deref()
            .unwrap_or_default()
            .contains("Found 12D3KooWpeer")
    );
}

#[tokio::test]
async fn test_handle_peer_lookup_result_failure_reopens_prompt() {
    let mut state = test_app_state();
    state.arm_peer_lookup("12D3KooWpeer".to_string());
    let state = Arc::new(Mutex::new(state));

    handle_peer_lookup_result(&state, "12D3KooWpeer", &[], Some("timed out")).await;

    let s = state.lock().await;
    assert!(s.last_peer_lookup.is_none());
    assert!(s.pending_peer_lookup.is_none());
    assert!(s.is_looking_up_peer());
    assert!(
        s.popup
            .as_deref()
            .unwrap_or_default()
            .contains("Peer lookup failed for 12D3KooWpeer: timed out")
    );
}

#[tokio::test]
async fn test_handle_peer_lookup_result_ignores_stale_query() {
    let mut state = test_app_state();
    state.arm_peer_lookup("12D3KooWexpected".to_string());
    let state = Arc::new(Mutex::new(state));

    handle_peer_lookup_result(
        &state,
        "12D3KooWother",
        &["/ip4/1.2.3.4/tcp/4001/p2p/12D3KooWother".to_string()],
        None,
    )
    .await;

    let s = state.lock().await;
    assert_eq!(s.pending_peer_lookup.as_deref(), Some("12D3KooWexpected"));
    assert!(s.last_peer_lookup.is_none());
    assert!(s.popup.is_none());
}
