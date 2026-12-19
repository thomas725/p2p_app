use super::*;
use crate::tui::state::AppState;
use crate::tui::test_helpers::{
    app_state_with_chat_messages, app_state_with_dm_messages, app_state_with_peers, test_app_state,
};
use crossterm::event::KeyCode;
use serial_test::serial;

// ── handle_navigation_key ──────────────────────────────────────────────────

#[tokio::test]
async fn test_nav_tab_cycles_forward() {
    let mut state = test_app_state();
    assert_eq!(state.active_tab, 0);
    handle_navigation_key(KeyCode::Tab, &mut state).await;
    assert_eq!(state.active_tab, 1);
    handle_navigation_key(KeyCode::Tab, &mut state).await;
    assert_eq!(state.active_tab, 2);
}

#[tokio::test]
async fn test_nav_tab_wraps_to_first() {
    let mut state = test_app_state();
    state.active_tab = state.dynamic_tabs.total_tab_count() - 1;
    handle_navigation_key(KeyCode::Tab, &mut state).await;
    assert_eq!(state.active_tab, 0);
}

#[tokio::test]
async fn test_nav_back_tab_cycles_backward() {
    let mut state = test_app_state();
    state.active_tab = 2;
    handle_navigation_key(KeyCode::BackTab, &mut state).await;
    assert_eq!(state.active_tab, 1);
}

#[tokio::test]
async fn test_nav_back_tab_wraps_to_last() {
    let mut state = test_app_state();
    handle_navigation_key(KeyCode::BackTab, &mut state).await;
    assert_eq!(state.active_tab, state.dynamic_tabs.total_tab_count() - 1);
}

#[tokio::test]
async fn test_nav_resets_scroll_offset() {
    let mut state = test_app_state();
    state.chat_scroll_offset = 5;
    handle_navigation_key(KeyCode::Tab, &mut state).await;
    assert_eq!(state.chat_scroll_offset, 0);
}

#[tokio::test]
async fn test_nav_cancels_nickname_edit() {
    let mut state = test_app_state();
    state.input_mode = p2p_app::InputMode::EditingNickname;
    handle_navigation_key(KeyCode::Tab, &mut state).await;
    assert!(!state.is_editing_nickname());
}

#[tokio::test]
async fn test_nav_other_key_is_noop() {
    let mut state = test_app_state();
    let active_tab_before = state.active_tab;
    handle_navigation_key(KeyCode::Enter, &mut state).await;
    assert_eq!(state.active_tab, active_tab_before);
}

// ── scroll_contacts_tab ──────────────────────────────────────────────────────

#[test]
fn test_scroll_peers_down() {
    let mut state = app_state_with_peers(3);
    scroll_contacts_tab(KeyCode::Down, &mut state);
    assert_eq!(state.peer_selection, 1);
}

#[test]
fn test_scroll_peers_up() {
    let mut state = app_state_with_peers(3);
    state.peer_selection = 2;
    scroll_contacts_tab(KeyCode::Up, &mut state);
    assert_eq!(state.peer_selection, 1);
}

#[test]
fn test_scroll_peers_no_overflow_below_zero() {
    let mut state = app_state_with_peers(3);
    scroll_contacts_tab(KeyCode::Up, &mut state);
    assert_eq!(state.peer_selection, 0);
}

#[test]
fn test_scroll_peers_no_overflow_above_max() {
    let mut state = app_state_with_peers(3);
    for _ in 0..5 {
        scroll_contacts_tab(KeyCode::Down, &mut state);
    }
    assert_eq!(state.peer_selection, 2);
}

#[test]
fn test_scroll_peers_noop_on_other_keys() {
    let mut state = app_state_with_peers(3);
    scroll_contacts_tab(KeyCode::Enter, &mut state);
    assert_eq!(state.peer_selection, 0);
}

#[test]
fn test_scroll_peers_page_down() {
    let mut state = app_state_with_peers(10);
    state.chat_area_height = 12; // page size = 10 visible data rows
    scroll_contacts_tab(KeyCode::PageDown, &mut state);
    assert_eq!(state.peer_selection, 9);
    scroll_contacts_tab(KeyCode::PageDown, &mut state);
    assert_eq!(state.peer_selection, 9); // clamped at last row
}

#[test]
fn test_scroll_peers_page_up() {
    let mut state = app_state_with_peers(10);
    state.chat_area_height = 12;
    state.peer_selection = 9;
    scroll_contacts_tab(KeyCode::PageUp, &mut state);
    assert_eq!(state.peer_selection, 0); // 9 - 10, clamped at 0
}

#[test]
fn test_scroll_peers_home_end() {
    let mut state = app_state_with_peers(10);
    state.peer_selection = 5;
    scroll_contacts_tab(KeyCode::End, &mut state);
    assert_eq!(state.peer_selection, 9);
    scroll_contacts_tab(KeyCode::Home, &mut state);
    assert_eq!(state.peer_selection, 0);
}

#[test]
fn test_scroll_peers_empty_list() {
    let mut state = test_app_state();
    scroll_contacts_tab(KeyCode::Down, &mut state);
    assert_eq!(state.peer_selection, 0);
}

// ── expected_group_page_size ───────────────────────────────────────────────

#[test]
fn test_group_page_size_is_one_larger_than_peer_page() {
    let mut state = test_app_state();
    state.chat_area_height = 12;
    // Contacts reserve a hint row inside the block; the Groups list does not, so a
    // full-page step must cover the extra row.
    assert_eq!(expected_contacts_page_size(&state), 10);
    assert_eq!(expected_group_page_size(&state), 11);
}

#[test]
fn test_group_page_size_never_zero() {
    let mut state = test_app_state();
    state.chat_area_height = 0;
    assert_eq!(expected_group_page_size(&state), 1);
}

// ── compute_new_peer_selection ─────────────────────────────────────────────

#[test]
fn test_compute_peer_selection_up() {
    assert_eq!(compute_new_peer_selection(KeyCode::Up, 5, 10, 5), 4);
}

#[test]
fn test_compute_peer_selection_up_clamps_at_zero() {
    assert_eq!(compute_new_peer_selection(KeyCode::Up, 0, 10, 5), 0);
}

#[test]
fn test_compute_peer_selection_down() {
    assert_eq!(compute_new_peer_selection(KeyCode::Down, 0, 10, 5), 1);
}

#[test]
fn test_compute_peer_selection_down_clamps_at_max() {
    assert_eq!(compute_new_peer_selection(KeyCode::Down, 9, 10, 5), 9);
}

#[test]
fn test_compute_peer_selection_down_on_empty_list() {
    assert_eq!(compute_new_peer_selection(KeyCode::Down, 0, 0, 5), 0);
}

#[test]
fn test_compute_peer_selection_page_size_zero_treated_as_one() {
    assert_eq!(compute_new_peer_selection(KeyCode::PageDown, 0, 10, 0), 1);
    assert_eq!(compute_new_peer_selection(KeyCode::PageUp, 2, 10, 0), 1);
}

#[test]
fn test_compute_peer_selection_page_down() {
    // Moves by exactly one page, clamped to the last row.
    assert_eq!(compute_new_peer_selection(KeyCode::PageDown, 0, 30, 10), 10);
    assert_eq!(
        compute_new_peer_selection(KeyCode::PageDown, 25, 30, 10),
        29
    );
}

#[test]
fn test_compute_peer_selection_page_up() {
    // Moves back by exactly one page, clamped at zero.
    assert_eq!(compute_new_peer_selection(KeyCode::PageUp, 25, 30, 10), 15);
    assert_eq!(compute_new_peer_selection(KeyCode::PageUp, 3, 30, 10), 0);
}

#[test]
fn test_compute_peer_selection_home_end() {
    assert_eq!(compute_new_peer_selection(KeyCode::Home, 7, 30, 10), 0);
    assert_eq!(compute_new_peer_selection(KeyCode::End, 7, 30, 10), 29);
}

#[test]
fn test_compute_peer_selection_other_key_noop() {
    assert_eq!(compute_new_peer_selection(KeyCode::Enter, 3, 10, 5), 3);
}

// ── scroll_chat_tab ─────────────────────────────────────────────────────

#[test]
fn test_scroll_chat_down() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    scroll_chat_tab(KeyCode::Down, &mut state);
    assert_eq!(state.chat_scroll_offset, 1);
    assert!(!state.auto_scroll.chat);
}

#[test]
fn test_scroll_chat_up() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    state.chat_scroll_offset = 3;
    scroll_chat_tab(KeyCode::Up, &mut state);
    assert_eq!(state.chat_scroll_offset, 2);
}

#[test]
fn test_scroll_chat_no_scroll_when_no_messages() {
    let mut state = test_app_state();
    scroll_chat_tab(KeyCode::Down, &mut state);
    assert_eq!(state.chat_scroll_offset, 0);
}

#[test]
fn test_scroll_chat_pgdn() {
    let mut state = app_state_with_chat_messages(20);
    state.auto_scroll.chat = false;
    // PAGE_SIZE = 8
    scroll_chat_tab(KeyCode::PageDown, &mut state);
    assert_eq!(state.chat_scroll_offset, 8);
}

#[test]
fn test_scroll_chat_home() {
    let mut state = app_state_with_chat_messages(20);
    state.chat_scroll_offset = 10;
    scroll_chat_tab(KeyCode::Home, &mut state);
    assert_eq!(state.chat_scroll_offset, 0);
}

#[test]
fn test_scroll_chat_end() {
    let mut state = app_state_with_chat_messages(20);
    scroll_chat_tab(KeyCode::End, &mut state);
    assert_eq!(state.chat_scroll_offset, 19);
}

#[test]
fn test_scroll_chat_end_clears_unread() {
    let mut state = app_state_with_chat_messages(20);
    state.auto_scroll.chat = false;
    state.chat_unread_count = 3;
    scroll_chat_tab(KeyCode::End, &mut state);
    assert!(state.auto_scroll.chat);
    assert_eq!(state.chat_unread_count, 0);
}

#[test]
fn test_scroll_chat_up_keeps_unread() {
    let mut state = app_state_with_chat_messages(20);
    state.auto_scroll.chat = false;
    state.chat_unread_count = 2;
    scroll_chat_tab(KeyCode::Up, &mut state);
    assert!(!state.auto_scroll.chat);
    assert_eq!(state.chat_unread_count, 2);
}

#[test]
fn test_scroll_chat_auto_scroll_stays_at_bottom_on_down() {
    let mut state = app_state_with_chat_messages(10);
    assert!(state.auto_scroll.chat);
    scroll_chat_tab(KeyCode::Down, &mut state);
    // auto_scroll = true -> Down: disable_auto sets offset=max, then scroll down keeps at max
    assert_eq!(state.chat_scroll_offset, 9);
    assert!(state.auto_scroll.chat);
}

#[test]
fn test_scroll_chat_up_disables_auto_scroll() {
    let mut state = app_state_with_chat_messages(10);
    assert!(state.auto_scroll.chat);
    scroll_chat_tab(KeyCode::Up, &mut state);
    // Up from auto-scrolled: disable_auto sets offset=max=9, auto=false; then scroll_up to 8
    assert_eq!(state.chat_scroll_offset, 8);
    assert!(!state.auto_scroll.chat);
}

// ── scroll_log_tab ──────────────────────────────────────────────────────

#[tokio::test]
#[serial]
async fn test_log_scroll_all() {
    // All log tests in one function because get_tui_logs() is global state shared across tests
    p2p_app::init_logging(); // ensure TUI_LOGS OnceLock is initialized
    p2p_app::logging::clear_tui_logs();

    // scroll_log_tab: down
    let mut state = test_app_state();
    let pre_len = p2p_app::get_tui_logs().len();
    p2p_app::push_log("a".to_string());
    p2p_app::push_log("b".to_string());
    p2p_app::push_log("c".to_string());
    let log_len = p2p_app::get_tui_logs().len();
    assert!(log_len >= pre_len.saturating_add(3));
    state.auto_scroll.log = false;
    scroll_log_tab(KeyCode::Down, &mut state);
    assert_eq!(state.log_scroll_offset, 1);
    // up
    scroll_log_tab(KeyCode::Up, &mut state);
    assert_eq!(state.log_scroll_offset, 0);

    // Wheel up from auto-scroll disables auto-scroll (the exact offset depends
    // on the global log length); wheel down from a manual position steps by
    // WHEEL_SCROLL_LINES.
    let mut state2 = test_app_state();
    p2p_app::push_log("log".to_string());
    state2.auto_scroll.log = true;
    mouse_scroll_log_tab(&mut state2, "up");
    assert!(!state2.auto_scroll.log);

    for i in 0..10 {
        p2p_app::push_log(format!("log {i}"));
    }
    state2.auto_scroll.log = false;
    state2.log_scroll_offset = 0;
    mouse_scroll_log_tab(&mut state2, "down");
    assert_eq!(state2.log_scroll_offset, 3);

    // handle_scroll_key dispatch to log tab
    let mut state3 = test_app_state();
    p2p_app::push_log("log entry".to_string());
    state3.auto_scroll.log = false;
    state3.active_tab = 3; // Log tab (after Chat, Peers, Groups)
    handle_scroll_key(KeyCode::Down, &mut state3).await;
    assert_eq!(state3.log_scroll_offset, 1);

    // handle_mouse_scroll dispatch to log tab
    let mut state4 = test_app_state();
    for i in 0..10 {
        p2p_app::push_log(format!("log {i}"));
    }
    state4.active_tab = 3; // Log tab
    state4.auto_scroll.log = false;
    handle_mouse_scroll(&mut state4, "down", None);
    assert_eq!(state4.log_scroll_offset, 3);
}

// ── mouse_scroll_chat_tab ────────────────────────────────────────────────

#[test]
fn test_mouse_scroll_chat_up_disables_auto_scroll() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    mouse_scroll_chat_tab(&mut state, "up");
    assert!(!state.auto_scroll.chat);
}

#[test]
fn test_mouse_scroll_chat_up_from_auto_anchors_at_bottom() {
    // Wheel up while auto-scrolled anchors at the bottom (max offset 9 for a
    // zero-height, single-line list) and then steps up by WHEEL_SCROLL_LINES.
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = true;
    mouse_scroll_chat_tab(&mut state, "up");
    assert!(!state.auto_scroll.chat);
    assert_eq!(state.chat_scroll_offset, 6);
}

#[test]
fn test_mouse_scroll_chat_down_to_bottom_reenables_auto_and_clears_unread() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    state.chat_scroll_offset = 8;
    state.chat_unread_count = 4;
    mouse_scroll_chat_tab(&mut state, "down");
    assert!(state.auto_scroll.chat);
    assert_eq!(state.chat_scroll_offset, 9);
    assert_eq!(state.chat_unread_count, 0);
}

#[test]
fn test_mouse_scroll_chat_down() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    mouse_scroll_chat_tab(&mut state, "down");
    assert_eq!(state.chat_scroll_offset, 3);
}

#[test]
fn test_mouse_scroll_chat_down_clamps() {
    let mut state = app_state_with_chat_messages(3);
    state.auto_scroll.chat = false;
    // max offset = 3 - 1 = 2
    mouse_scroll_chat_tab(&mut state, "down");
    assert_eq!(state.chat_scroll_offset, 2);
}

// (log tests consolidated in test_log_scroll_all above — avoids parallel global state conflicts)

// ── DM tab scroll helpers ────────────────────────────────────────────────

/// Helper: create state with multiple messages from the same peer for broadcast section testing
fn state_with_broadcasts_from_peer(peer_id: &str, count: usize) -> AppState {
    let mut state = test_app_state();
    for i in 0..count {
        state.messages.push_back(DisplayMessage {
            text: format!("msg {i}"),
            sender_peer_id: Some(peer_id.to_string()),
        });
        state.message_ids.push_back(Some(format!("id-{i}")));
    }
    state
}

#[test]
fn test_scroll_broadcast_section_heals_missing_state() {
    // A tab can receive input before the renderer inserts its clone-local
    // default. The keyboard handler must still move both canonical panes.
    let mut state = state_with_broadcasts_from_peer("peer-heal-broadcast", 10);
    assert!(
        !state
            .dm_broadcast_scroll_state
            .contains_key("peer-heal-broadcast")
    );

    // A fresh pane is pinned to the tail (`auto_scroll = true`), so `Up`
    // detaches it at the last offset and steps back one row.
    scroll_broadcast_section(KeyCode::Up, &mut state, "peer-heal-broadcast");

    assert_eq!(
        state.dm_broadcast_scroll_state.get("peer-heal-broadcast"),
        Some(&(8, false))
    );
}

#[test]
fn test_scroll_dm_section_heals_missing_state() {
    let mut state = app_state_with_dm_messages("peer-heal-dm", 10);
    state.dm_scroll_state.remove("peer-heal-dm");
    state.dm_unread_count.insert("peer-heal-dm".to_string(), 2);

    // Heal at a detached position first; reaching the tail again clears unread.
    scroll_dm_section(KeyCode::Up, &mut state, "peer-heal-dm");
    assert_eq!(state.dm_scroll_state.get("peer-heal-dm"), Some(&(8, false)));
    assert_eq!(state.dm_unread_count.get("peer-heal-dm").copied(), Some(2));

    scroll_dm_section(KeyCode::End, &mut state, "peer-heal-dm");

    assert_eq!(state.dm_scroll_state.get("peer-heal-dm"), Some(&(9, true)));
    assert_eq!(state.dm_unread_count.get("peer-heal-dm").copied(), None);
}

#[test]
fn test_mouse_scroll_dm_tab_heals_missing_state() {
    // Wheel input targets a pane by row, so both halves must self-heal even if
    // no frame has projected their scroll state yet.
    let mut state = state_with_broadcasts_from_peer("peer-heal-wheel", 10);
    state.active_tab = state.open_dm_tab("peer-heal-wheel");
    state.chat_area_height = 20;
    state.last_mouse_row = 5;
    state.dm_broadcast_scroll_state.remove("peer-heal-wheel");

    // A healed pane starts pinned to the tail; wheel up detaches it.
    assert!(handle_mouse_scroll(
        &mut state,
        "up",
        Some("peer-heal-wheel")
    ));
    assert_eq!(
        state.dm_broadcast_scroll_state.get("peer-heal-wheel"),
        Some(&(0, false))
    );

    let mut state = app_state_with_dm_messages("peer-heal-wheel-dm", 10);
    state.active_tab = state.open_dm_tab("peer-heal-wheel-dm");
    state.chat_area_height = 20;
    state.last_mouse_row = 15;
    state.dm_scroll_state.remove("peer-heal-wheel-dm");

    assert!(handle_mouse_scroll(
        &mut state,
        "up",
        Some("peer-heal-wheel-dm")
    ));
    assert_eq!(
        state.dm_scroll_state.get("peer-heal-wheel-dm"),
        Some(&(0, false))
    );
}

#[test]
fn test_scroll_broadcast_section_down() {
    let mut state = state_with_broadcasts_from_peer("peer-b", 10);
    state
        .dm_broadcast_scroll_state
        .insert("peer-b".to_string(), (0, false));
    // Default height (chat_area_height = 0) clamps the pane to a single
    // visible line, so Down advances exactly one step.
    scroll_broadcast_section(KeyCode::Down, &mut state, "peer-b");
    let (offset, auto) = state.dm_broadcast_scroll_state.get("peer-b").unwrap();
    assert_eq!(*offset, 1);
    assert!(!auto);
}

#[test]
fn test_scroll_dm_section_down() {
    let mut state = app_state_with_dm_messages("peer-dm", 10);
    state
        .dm_scroll_state
        .insert("peer-dm".to_string(), (0, false));
    scroll_dm_section(KeyCode::Down, &mut state, "peer-dm");
    let (offset, auto) = state.dm_scroll_state.get("peer-dm").unwrap();
    assert_eq!(*offset, 1);
    assert!(!auto);
}

// ── DM pane geometry ────────────────────────────────────────────────────────

#[test]
fn test_dm_pane_visible_lines_matches_dm_split() {
    // A 30-row terminal: chat_area_height = 30 - 10 = 20 inner chat lines; the
    // DM pane is half of (20 + 2) = 11 rows, minus its 2 border rows = 9.
    let mut state = test_app_state();
    state.chat_area_height = 20;
    assert_eq!(dm_pane_visible_lines(&state), 9);

    // Smallest non-empty terminal (chat_area_height = 0) yields one line.
    state.chat_area_height = 0;
    assert_eq!(dm_pane_visible_lines(&state), 1);
}

#[test]
fn test_scroll_dm_section_end_clamps_at_last_visible_line() {
    // 10 messages in a pane that shows 9 lines: End lands the offset at 1
    // (10 - 9), the last scrollable position, not 9 (which would drop messages).
    let mut state = app_state_with_dm_messages("peer-dm", 10);
    state.chat_area_height = 20;
    state
        .dm_scroll_state
        .insert("peer-dm".to_string(), (0, false));
    scroll_dm_section(KeyCode::End, &mut state, "peer-dm");
    let (offset, auto) = state.dm_scroll_state.get("peer-dm").unwrap();
    assert_eq!(*offset, 1);
    assert!(auto);
}

#[test]
fn test_scroll_dm_section_end_clears_unread() {
    let mut state = app_state_with_dm_messages("peer-dm", 10);
    state.chat_area_height = 20;
    state
        .dm_scroll_state
        .insert("peer-dm".to_string(), (0, false));
    state.dm_unread_count.insert("peer-dm".to_string(), 4);

    scroll_dm_section(KeyCode::End, &mut state, "peer-dm");

    assert!(
        state
            .dm_scroll_state
            .get("peer-dm")
            .is_some_and(|(_, a)| *a)
    );
    assert_eq!(state.dm_unread_count.get("peer-dm").copied(), None);
}

#[test]
fn test_scroll_dm_section_up_keeps_unread() {
    let mut state = app_state_with_dm_messages("peer-dm", 10);
    state.chat_area_height = 20;
    state
        .dm_scroll_state
        .insert("peer-dm".to_string(), (5, false));
    state.dm_unread_count.insert("peer-dm".to_string(), 2);

    scroll_dm_section(KeyCode::Up, &mut state, "peer-dm");

    assert!(
        !state
            .dm_scroll_state
            .get("peer-dm")
            .is_some_and(|(_, a)| *a)
    );
    assert_eq!(state.dm_unread_count.get("peer-dm").copied(), Some(2));
}

#[test]
fn test_scroll_group_chat_end_clears_unread() {
    let mut state = test_app_state();
    state.group_messages.insert(
        "g1".to_string(),
        (0..10).map(|i| format!("Group {i}")).collect(),
    );
    state
        .group_scroll_state
        .insert("g1".to_string(), (0, false));
    state.group_unread_count.insert("g1".to_string(), 3);

    scroll_group_chat_tab(KeyCode::End, &mut state, "g1");

    assert!(state.group_scroll_state.get("g1").is_some_and(|(_, a)| *a));
    assert_eq!(state.group_unread_count.get("g1").copied(), None);
}

#[test]
fn test_scroll_group_chat_up_keeps_unread() {
    let mut state = test_app_state();
    state.group_messages.insert(
        "g1".to_string(),
        (0..10).map(|i| format!("Group {i}")).collect(),
    );
    state
        .group_scroll_state
        .insert("g1".to_string(), (5, false));
    state.group_unread_count.insert("g1".to_string(), 3);

    scroll_group_chat_tab(KeyCode::Up, &mut state, "g1");

    assert!(!state.group_scroll_state.get("g1").is_some_and(|(_, a)| *a));
    assert_eq!(state.group_unread_count.get("g1").copied(), Some(3));
}

#[test]
fn test_scroll_broadcast_section_noop_when_empty() {
    let mut state = test_app_state();
    let peer_id = "peer-empty";
    scroll_broadcast_section(KeyCode::Down, &mut state, peer_id);
    // no panic, no crash
}

#[test]
fn test_scroll_dm_section_noop_when_no_state() {
    let mut state = test_app_state();
    scroll_dm_section(KeyCode::Down, &mut state, "peer-none");
    // no panic, no crash
}

// ── Mouse scroll DM helpers ──────────────────────────────────────────────

#[test]
fn test_mouse_scroll_dm_section_scrolls_up() {
    let mut offset = 5usize;
    let mut auto = false;
    mouse_scroll_dm_section(&mut offset, &mut auto, "up", 100);
    assert_eq!(offset, 2);
    assert!(!auto);
}

#[test]
fn test_mouse_scroll_dm_section_up_disables_auto_scroll() {
    // Wheel up while auto-scrolled anchors at the bottom, then steps up.
    let mut offset = 5usize;
    let mut auto = true;
    mouse_scroll_dm_section(&mut offset, &mut auto, "up", 100);
    assert!(!auto);
    assert_eq!(offset, 97);
}

#[test]
fn test_mouse_scroll_dm_section_down_to_bottom_reenables_auto_scroll() {
    let mut offset = 98usize;
    let mut auto = false;
    mouse_scroll_dm_section(&mut offset, &mut auto, "down", 100);
    assert!(auto);
    assert_eq!(offset, 100);
}

#[test]
fn test_mouse_scroll_dm_section_clamps_at_zero() {
    let mut offset = 1usize;
    let mut auto = false;
    mouse_scroll_dm_section(&mut offset, &mut auto, "up", 100);
    assert_eq!(offset, 0);
}

#[test]
fn test_mouse_scroll_dm_section_empty_list() {
    let mut offset = 0usize;
    let mut auto = false;
    mouse_scroll_dm_section(&mut offset, &mut auto, "up", 0);
    assert_eq!(offset, 0);
}

// ── handle_scroll_key dispatch ──────────────────────────────────────────

#[tokio::test]
async fn test_handle_scroll_key_chat_tab() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    state.active_tab = 0;
    handle_scroll_key(KeyCode::Down, &mut state).await;
    assert_eq!(state.chat_scroll_offset, 1);
}

#[tokio::test]
async fn test_handle_scroll_key_peers_tab() {
    let mut state = app_state_with_peers(5);
    state.active_tab = 1;
    handle_scroll_key(KeyCode::Down, &mut state).await;
    assert_eq!(state.peer_selection, 1);
}

#[tokio::test]
async fn test_handle_scroll_key_dm_tab_broadcast_section() {
    let mut state = state_with_broadcasts_from_peer("peer-sk-bc", 10);
    state
        .dm_broadcast_scroll_state
        .insert("peer-sk-bc".to_string(), (0, false));
    state.active_tab = state.dynamic_tabs.add_dm_tab("peer-sk-bc".to_string());
    state.chat_area_height = 20;
    state.last_mouse_row = 5; // above mid_row -> broadcast section

    handle_scroll_key(KeyCode::Down, &mut state).await;

    let (offset, _) = state.dm_broadcast_scroll_state.get("peer-sk-bc").unwrap();
    assert_eq!(*offset, 1);
}

#[tokio::test]
async fn test_handle_scroll_key_dm_tab_dm_section() {
    let mut state = app_state_with_dm_messages("peer-sk-dm", 10);
    state
        .dm_scroll_state
        .insert("peer-sk-dm".to_string(), (0, false));
    state.active_tab = state.dynamic_tabs.add_dm_tab("peer-sk-dm".to_string());
    state.chat_area_height = 20;
    state.last_mouse_row = 15; // below mid_row -> DM section

    handle_scroll_key(KeyCode::Down, &mut state).await;

    let (offset, _) = state.dm_scroll_state.get("peer-sk-dm").unwrap();
    assert_eq!(*offset, 1);
}

// (log tab dispatch tested in test_log_scroll_all above)

// ── handle_mouse_scroll dispatch ─────────────────────────────────────────

#[test]
fn test_handle_mouse_scroll_chat_tab() {
    let mut state = app_state_with_chat_messages(10);
    state.auto_scroll.chat = false;
    handle_mouse_scroll(&mut state, "down", None);
    assert_eq!(state.chat_scroll_offset, 3);
}

fn tab_index(state: &AppState, content: &p2p_app::tui_tabs::TabContent) -> usize {
    (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| &state.dynamic_tabs.tab_index_to_content(idx) == content)
        .unwrap_or(0)
}

fn two_network_peers() -> Vec<p2p_app::network_config::NetworkPeer> {
    (1..=2)
        .map(|id| p2p_app::network_config::NetworkPeer {
            id,
            kind: "bootstrap".to_string(),
            multiaddr: format!("/ip4/127.0.0.{id}/tcp/4001"),
            created_at: "2026-01-01 00:00:00".to_string(),
        })
        .collect()
}

fn two_shares() -> Vec<p2p_app::shares::Share> {
    (1..=2)
        .map(|id| p2p_app::shares::Share {
            share_id: format!("share-{id}"),
            owner_user_id: "user".to_string(),
            name: format!("Share {id}"),
            kind: p2p_app::shares::ShareKind::Private,
            public_write: false,
            local_root: None,
            revision: 1,
            manifest: None,
        })
        .collect()
}

#[test]
fn test_handle_mouse_scroll_contacts_moves_selection() {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.peer_selection = 0;

    assert!(handle_mouse_scroll(&mut state, "down", None));
    assert_eq!(state.peer_selection, 1);
    assert!(handle_mouse_scroll(&mut state, "up", None));
    assert_eq!(state.peer_selection, 0);
}

#[test]
fn test_handle_mouse_scroll_groups_moves_selection() {
    let mut state = test_app_state();
    state.active_tab = tab_index(&state, &p2p_app::tui_tabs::TabContent::Groups);
    state.group_summaries = (1..=2)
        .map(|id| p2p_app::groups::GroupSummary {
            group: p2p_app::generated::models_queryable::Group {
                id,
                group_id: format!("g-{id}"),
                display_name: format!("Group {id}"),
                is_private: 0,
                created_at: chrono::NaiveDateTime::default(),
            },
            member_count: 1,
        })
        .collect();
    state.group_selection = 0;

    assert!(handle_mouse_scroll(&mut state, "down", None));
    assert_eq!(state.group_selection, 1);
    assert!(handle_mouse_scroll(&mut state, "up", None));
    assert_eq!(state.group_selection, 0);
}

#[test]
fn test_handle_mouse_scroll_settings_moves_selection() {
    let mut state = test_app_state();
    state.active_tab = tab_index(&state, &p2p_app::tui_tabs::TabContent::Settings);
    state.network_peers = two_network_peers();
    state.network_peer_selection = 0;

    assert!(handle_mouse_scroll(&mut state, "down", None));
    assert_eq!(state.network_peer_selection, 1);
    assert!(handle_mouse_scroll(&mut state, "up", None));
    assert_eq!(state.network_peer_selection, 0);
}

#[test]
fn test_handle_mouse_scroll_shares_moves_selection() {
    let mut state = test_app_state();
    state.active_tab = tab_index(&state, &p2p_app::tui_tabs::TabContent::Shares);
    state.shares = two_shares();
    state.share_selection = 0;

    assert!(handle_mouse_scroll(&mut state, "down", None));
    assert_eq!(state.share_selection, 1);
    assert!(handle_mouse_scroll(&mut state, "up", None));
    assert_eq!(state.share_selection, 0);
}

#[test]
fn test_handle_mouse_scroll_peer_info_is_noop() {
    let mut state = test_app_state();
    state.active_tab = state
        .dynamic_tabs
        .add_peer_info_tab("peer-wheel-unit".to_string());

    assert!(!handle_mouse_scroll(&mut state, "down", None));
    assert_eq!(state.peer_selection, 0);
    assert_eq!(state.chat_scroll_offset, 0);
}

#[test]
fn test_handle_mouse_scroll_list_ignores_unknown_direction() {
    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.peer_selection = 0;

    assert!(!handle_mouse_scroll(&mut state, "sideways", None));
    assert_eq!(state.peer_selection, 0);
}

// ── handle_mouse_scroll: Direct tab ─────────────────────────────────────

#[test]
fn test_handle_mouse_scroll_dm_tab_broadcast_section() {
    // Scrolling in the broadcast (top) half of a DM tab
    let mut state = state_with_broadcasts_from_peer("peer-dm-scroll", 10);
    state
        .dm_broadcast_scroll_state
        .insert("peer-dm-scroll".to_string(), (0, false));
    state.active_tab = state.dynamic_tabs.add_dm_tab("peer-dm-scroll".to_string());
    state.chat_area_height = 20; // DM pane starts at row 12
    state.last_mouse_row = 5; // above the split -> broadcast section

    handle_mouse_scroll(&mut state, "down", Some("peer-dm-scroll"));

    // The 11-row top pane shows 9 messages, so a 10-message list can only
    // scroll one row before bottom-aligning.
    let (offset, _) = state
        .dm_broadcast_scroll_state
        .get("peer-dm-scroll")
        .unwrap();
    assert_eq!(*offset, 1);
}

#[test]
fn test_handle_mouse_scroll_dm_tab_dm_section() {
    // Scrolling in the DM (bottom) half of a DM tab
    let mut state = app_state_with_dm_messages("peer-dm-scroll-2", 10);
    state
        .dm_scroll_state
        .insert("peer-dm-scroll-2".to_string(), (0, false));
    state.active_tab = state
        .dynamic_tabs
        .add_dm_tab("peer-dm-scroll-2".to_string());
    state.chat_area_height = 20; // DM pane starts at row 12
    state.last_mouse_row = 15; // below the split -> DM section

    handle_mouse_scroll(&mut state, "down", Some("peer-dm-scroll-2"));

    // The 11-row bottom pane shows 9 messages, so the 10-message list clamps at
    // offset 1 (bottom-aligned) rather than stepping a full wheel page.
    let (offset, _) = state.dm_scroll_state.get("peer-dm-scroll-2").unwrap();
    assert_eq!(*offset, 1);
}

#[test]
fn test_handle_mouse_scroll_dm_bottom_clears_unread() {
    let mut state = app_state_with_dm_messages("peer-dm-scroll-3", 10);
    state.chat_area_height = 20;
    state
        .dm_scroll_state
        .insert("peer-dm-scroll-3".to_string(), (0, false));
    state
        .dm_unread_count
        .insert("peer-dm-scroll-3".to_string(), 5);
    state.active_tab = state
        .dynamic_tabs
        .add_dm_tab("peer-dm-scroll-3".to_string());
    state.last_mouse_row = 15; // DM (bottom) pane

    handle_mouse_scroll(&mut state, "down", Some("peer-dm-scroll-3"));

    assert!(
        state
            .dm_scroll_state
            .get("peer-dm-scroll-3")
            .is_some_and(|(_, a)| *a)
    );
    assert_eq!(state.dm_unread_count.get("peer-dm-scroll-3").copied(), None);
}

#[test]
fn test_handle_mouse_scroll_group_bottom_clears_unread() {
    let mut state = test_app_state();
    state.group_messages.insert(
        "g-mouse".to_string(),
        (0..10).map(|i| format!("Group {i}")).collect(),
    );
    // With `chat_area_height = 0` the pane shows one item, so 10 messages give
    // a max offset of 9; starting at 8 lets a wheel-down reach the tail.
    state
        .group_scroll_state
        .insert("g-mouse".to_string(), (8, false));
    state.group_unread_count.insert("g-mouse".to_string(), 4);
    state.active_tab = state
        .dynamic_tabs
        .add_group_tab("g-mouse".to_string(), "Group".to_string());

    handle_mouse_scroll(&mut state, "down", None);

    assert!(
        state
            .group_scroll_state
            .get("g-mouse")
            .is_some_and(|(_, a)| *a)
    );
    assert_eq!(state.group_unread_count.get("g-mouse").copied(), None);
}

#[test]
fn test_dm_pane_first_row_scales_with_chat_height() {
    let mut state = test_app_state();
    state.chat_area_height = 10;
    // (10 + 3) / 2 + 1 = 7
    assert_eq!(dm_pane_first_row(&state), 7);
    state.chat_area_height = 0;
    assert_eq!(dm_pane_first_row(&state), 2);
}

#[test]
fn test_clear_unread_on_bottom_only_when_reengaging() {
    let mut unread = std::collections::HashMap::from([("peer-a".to_string(), 3usize)]);
    clear_unread_on_bottom(&mut unread, "peer-a", false, true);
    assert!(!unread.contains_key("peer-a"));

    let mut unread2 = std::collections::HashMap::from([("peer-a".to_string(), 2usize)]);
    clear_unread_on_bottom(&mut unread2, "peer-a", true, true);
    assert_eq!(unread2.get("peer-a"), Some(&2));
}
