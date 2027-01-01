// TUI message-search tests: hit formatting, the query/overlay state machine
// and the DB-backed submit path.

use super::*;
use crate::tui::state::{MessageSearchState, MessageSelection};
use crate::tui::test_helpers::test_app_state;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use p2p_app::tui_tabs::TabContent;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn with_test_db(f: impl FnOnce()) {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("search.db");
    p2p_app::db::set_db_url(db_path.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    f();
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

fn dt(day: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 1, day)
        .unwrap()
        .and_time(NaiveTime::from_hms_opt(10, 0, 0).unwrap())
}

fn broadcast_row(
    id: i32,
    content: &str,
    msg_id: Option<&str>,
    sent: i32,
) -> p2p_app::generated::models_queryable::Message {
    p2p_app::generated::models_queryable::Message {
        id,
        created_at: dt(id.unsigned_abs()),
        content: content.to_string(),
        peer_id: None,
        topic: p2p_app::CHAT_TOPIC.to_string(),
        sent,
        is_direct: 0,
        target_peer: None,
        msg_id: msg_id.map(str::to_string),
        reply_to_json: None,
        sent_at: None,
        sender_nickname: None,
        attachment_json: None,
        encrypted: 0,
        deleted_at: None,
        edited_at: None,
    }
}

fn overlay_with(hits: usize) -> MessageSearchState {
    MessageSearchState {
        query: "q".to_string(),
        hits: (0..hits)
            .map(|i| MessageSearchHit {
                anchor: Some(MessageSelection::WireId(format!("hit-{i}"))),
                line: format!("10:0{i} [TestUser] row {i}"),
            })
            .collect(),
        cursor: hits.saturating_sub(1),
    }
}

#[test]
fn format_message_hits_uses_canonical_transcript_rules() {
    let row = broadcast_row(1, "find me", Some("wire-1"), 0);
    let hits = format_message_hits(&[row], "TestUser", &HashMap::new(), &HashMap::new());
    assert_eq!(hits.len(), 1);
    // Own-row sender tag uses the supplied own label, and the line follows the
    // canonical `{ts} [{sender}] {body}` transcript shape.
    assert_eq!(hits[0].line, "2026-01-01 10:00:00 [TestUser] find me");
    assert_eq!(
        hits[0].anchor,
        Some(MessageSelection::WireId("wire-1".to_string()))
    );
}

#[test]
fn format_message_hits_anchor_falls_back_to_db_id_for_sent_rows() {
    let sent = broadcast_row(2, "sent unsafely", None, 1);
    let incoming = broadcast_row(3, "incoming without id", None, 0);
    let hits = format_message_hits(
        &[sent, incoming],
        "TestUser",
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(hits[0].anchor, Some(MessageSelection::DbId(2)));
    // An incoming row with no wire id cannot be anchored: the transcript's
    // db-id list only tracks sent rows, so a jump would target nothing.
    assert_eq!(hits[1].anchor, None);
}

#[test]
fn begin_and_cancel_message_search_editor() {
    let mut state = test_app_state();
    state.begin_message_search();
    assert!(state.is_searching_messages());
    assert!(state.is_modal_editor());
    state.cancel_message_search_editor();
    assert!(!state.is_searching_messages());
    assert!(state.message_search.is_none());
}

#[test]
fn close_message_search_and_cursor_clamp() {
    let mut state = test_app_state();
    state.message_search = Some(overlay_with(3));
    assert!(state.move_message_search_cursor(-1));
    assert!(state.move_message_search_cursor(-10));
    let search = state.message_search.as_ref().unwrap();
    assert_eq!(search.cursor, 0, "cursor clamps at the top");
    assert!(!state.move_message_search_cursor(-1), "no-op at the edge");
    state.move_message_search_cursor(10);
    assert_eq!(state.message_search.as_ref().unwrap().cursor, 2);
    assert!(state.close_message_search());
    assert!(!state.close_message_search(), "closing twice is a no-op");
}

#[test]
fn jump_to_message_search_hit_anchors_the_conversation() {
    let mut state = test_app_state();
    state.message_search = Some(overlay_with(2));
    state.jump_to_message_search_hit(&TabContent::Chat);
    assert_eq!(
        state.message_selection.get("chat"),
        Some(&MessageSelection::WireId("hit-1".to_string()))
    );
    // A hit without an anchor is a no-op.
    state.message_search = Some(MessageSearchState {
        query: "q".to_string(),
        hits: vec![MessageSearchHit {
            anchor: None,
            line: "x".to_string(),
        }],
        cursor: 0,
    });
    assert!(!state.jump_to_message_search_hit(&TabContent::Chat));
    // A non-chat tab has no conversation key.
    assert!(!state.jump_to_message_search_hit(&TabContent::Contacts));
}

#[test]
fn submit_message_search_runs_the_scoped_query() {
    with_test_db(|| {
        p2p_app::save_message("hello world", None, p2p_app::CHAT_TOPIC, false, None)
            .expect("seed broadcast");
        p2p_app::save_message("nothing here", None, p2p_app::CHAT_TOPIC, false, None)
            .expect("seed other");

        let mut state = test_app_state();
        state.begin_message_search();
        state.chat_input.insert_str("HELLO");
        state.submit_message_search(&TabContent::Chat);

        assert!(!state.is_searching_messages(), "back to chat mode");
        let search = state.message_search.as_ref().expect("overlay");
        assert_eq!(search.hits.len(), 1);
        assert!(search.hits[0].line.contains("hello world"));
        assert_eq!(search.cursor, 0, "single hit is highlighted");

        // Reopening the box drops the previous overlay (a new query replaces
        // it), and an empty submit is a no-op that never searches.
        state.begin_message_search();
        state.submit_message_search(&TabContent::Chat);
        assert!(
            state.message_search.is_none(),
            "reopening the query box drops the previous results; an empty submit searches nothing"
        );
    });
}

#[test]
fn submit_message_search_without_matches_still_shows_the_overlay() {
    with_test_db(|| {
        let mut state = test_app_state();
        state.begin_message_search();
        state.chat_input.insert_str("zzz-no-such-row");
        state.submit_message_search(&TabContent::Chat);
        let search = state.message_search.as_ref().expect("overlay");
        assert!(search.hits.is_empty(), "no matches is visible feedback");
    });
}
