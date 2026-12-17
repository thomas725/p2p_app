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
#![allow(clippy::used_underscore_binding, clippy::arithmetic_side_effects)]

use super::*;
use crate::tui::state::focus_after_close;
use crate::tui::test_helpers::{app_state_with_dm_messages, app_state_with_peers, test_app_state};
use p2p_app::tui_tabs::TabContent;
use std::collections::HashMap;
use tempfile::TempDir;

/// Build a state parked on Settings with enough room for every Settings row.
fn settings_click_state() -> (TempDir, AppState) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("settings-click.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let mut state = test_app_state();
    state.active_tab = (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(idx),
                TabContent::Settings
            )
        })
        .unwrap();
    state.terminal_width = 120;
    state.chat_area_height = 100;
    (dir, state)
}

/// Global terminal row and column of the `nth` visual Info row targeting `peer_id`.
fn settings_peer_row(state: &AppState, peer_id: &str, nth: usize) -> (u16, u16) {
    let render_state = crate::tui::render_loop::app_state_to_render_state(state);
    let terminal_width = u16::try_from(state.terminal_width).unwrap_or(u16::MAX);
    let (settings_rect, info_rect) = p2p_app::tui_render::settings_pane_rects(
        ratatui::layout::Rect::new(0, 1, terminal_width, 1),
    );
    let (settings_lines, info_lines) = p2p_app::tui_render::settings_pane_visual_lines(
        &render_state,
        usize::from(settings_rect.width.saturating_sub(2)),
        usize::from(info_rect.width.saturating_sub(2)),
    );
    let (column, lines) = if settings_lines
        .iter()
        .any(|line| line.peer_id.as_deref() == Some(peer_id))
    {
        (settings_rect.x, settings_lines)
    } else {
        (info_rect.x, info_lines)
    };
    let index = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.peer_id.as_deref() == Some(peer_id))
        .nth(nth)
        .map_or_else(|| panic!("no Info row for {peer_id}"), |(index, _)| index);
    (
        u16::try_from(index.saturating_add(2)).unwrap(),
        column.saturating_add(2),
    )
}

/// Global terminal row of the first informational Info row with `prefix`.
fn settings_info_row(state: &AppState, prefix: &str) -> u16 {
    let render_state = crate::tui::render_loop::app_state_to_render_state(state);
    let terminal_width = u16::try_from(state.terminal_width).unwrap_or(u16::MAX);
    let (settings_rect, info_rect) = p2p_app::tui_render::settings_pane_rects(
        ratatui::layout::Rect::new(0, 1, terminal_width, 1),
    );
    let (_, info_lines) = p2p_app::tui_render::settings_pane_visual_lines(
        &render_state,
        usize::from(settings_rect.width.saturating_sub(2)),
        usize::from(info_rect.width.saturating_sub(2)),
    );
    let index = info_lines
        .iter()
        .position(|line| line.text.starts_with(prefix) && line.peer_id.is_none())
        .unwrap_or_else(|| panic!("no informational Info row {prefix:?}"));
    u16::try_from(index.saturating_add(2)).unwrap()
}

// ── handle_tab_click ──────────────────────────────────────────────────

/// Mirrors `handle_tab_click`'s ratatui layout: every tab is `" "+title+" "`,
/// with a one-column `"|"` divider between tabs that belongs to neither.
/// Returns `(tab_start, title_end, tab_end)` in display columns. The test titles
/// are all ASCII, so byte length equals display width here.
fn tab_span(titles: &[String], idx: usize) -> (usize, usize, usize) {
    let mut col = 0;
    for (i, title) in titles.iter().enumerate() {
        let title_end = col + 1 + title.len();
        let tab_end = title_end + 1;
        if i == idx {
            return (col, title_end, tab_end);
        }
        col = tab_end + 1;
    }
    (col, col, col)
}

#[test]
fn focus_after_close_keeps_a_valid_tab() {
    // Closing a tab shifts focus down only when it was at or after the closed
    // one; an earlier tab is unaffected, and closing the first tab lands on 0.
    assert_eq!(focus_after_close(0, 2), 0); // focus before the closed tab
    assert_eq!(focus_after_close(2, 2), 1); // focus on the closed tab
    assert_eq!(focus_after_close(4, 2), 3); // focus after the closed tab
    assert_eq!(focus_after_close(0, 0), 0); // saturating: closing the first tab
}

#[test]
fn test_tab_click_switches_tab() {
    let mut state = test_app_state();
    let titles = state.dynamic_tabs.all_titles();
    let (_, title_end, _) = tab_span(&titles, 1); // "Contacts"
    let handled = handle_tab_click(&mut state, u16::try_from(title_end - 1).unwrap(), &titles);
    assert!(handled);
    assert_eq!(state.active_tab, 1);
}

#[test]
fn test_tab_click_same_tab_noop() {
    let mut state = test_app_state();
    let titles = state.dynamic_tabs.all_titles();
    let (_, title_end, _) = tab_span(&titles, 0); // active tab "Chat"
    let handled = handle_tab_click(&mut state, u16::try_from(title_end - 1).unwrap(), &titles);
    assert!(!handled);
    assert_eq!(state.active_tab, 0);
}

#[test]
fn test_tab_click_finalizes_contacts_search() {
    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    state.active_tab = 1;
    state.contacts_all = state.contacts.clone();
    state.begin_contact_search();
    state.chat_input.insert_str("peer1");
    state.set_contact_search("peer1");
    assert!(state.is_searching_contacts());

    let titles = state.dynamic_tabs.all_titles();
    let (_, title_end, _) = tab_span(&titles, 2); // "Groups"
    assert!(handle_tab_click(
        &mut state,
        u16::try_from(title_end - 1).unwrap(),
        &titles
    ));

    assert_eq!(state.active_tab, 2);
    assert!(!state.is_searching_contacts());
    assert_eq!(state.contact_search, "peer1");
    assert_eq!(state.chat_input.lines().join("\n"), "");
}

#[test]
fn test_tab_click_divider_between_tabs_does_nothing() {
    let mut state = test_app_state();
    let titles = state.dynamic_tabs.all_titles();
    let (_, _, chat_tab_end) = tab_span(&titles, 0);
    // `chat_tab_end` is the `|` divider column drawn between Chat and Peers.
    let handled = handle_tab_click(&mut state, u16::try_from(chat_tab_end).unwrap(), &titles);
    assert!(!handled);
    assert_eq!(state.active_tab, 0);
}

#[test]
fn test_tab_click_out_of_bounds() {
    let mut state = test_app_state();
    let titles = state.dynamic_tabs.all_titles();
    let handled = handle_tab_click(&mut state, 999, &titles);
    assert!(!handled);
}

#[test]
fn test_tab_click_close_button_clears_dm_typing() {
    // The mouse `[X]` must run the same cleanup as Ctrl+W.
    let mut state = app_state_with_dm_messages("p1", 3);
    assert!(state.receive_typing("p1", true));
    assert!(state.typing_peers.contains_key("p1"));

    let titles = state.dynamic_tabs.all_titles();
    let dm_idx = titles.iter().position(|t| t.contains("[X]")).unwrap();
    let (_, title_end, _) = tab_span(&titles, dm_idx);
    assert!(handle_tab_click(
        &mut state,
        u16::try_from(title_end - 1).unwrap(),
        &titles
    ));

    assert!(!state.typing_peers.contains_key("p1"));
    assert!(!state.typing_sent_at.contains_key("p1"));
}

#[test]
fn test_tab_click_close_button_on_dm_tab() {
    // Use a short peer ID so short_id() doesn't truncate
    let mut state = app_state_with_dm_messages("p1", 3);
    let titles = state.dynamic_tabs.all_titles();
    let dm_idx = titles.iter().position(|t| t.contains("[X]")).unwrap();
    let (_, title_end, _) = tab_span(&titles, dm_idx);
    // The close button occupies the last three title columns: `[X]`.
    let close_col = title_end - 1;
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    let handled = handle_tab_click(&mut state, u16::try_from(close_col).unwrap(), &titles);
    assert!(handled);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before - 1);
    // Closing a tab *after* the active one must not steal focus.
    assert_eq!(state.active_tab, 0);
}

#[test]
fn test_tab_click_close_button_on_peer_info_tab() {
    let mut state = app_state_with_dm_messages("p1", 3);
    state.dynamic_tabs.add_peer_info_tab("p1".to_string());
    let titles = state.dynamic_tabs.all_titles();
    let info_idx = titles.iter().position(|t| t.starts_with("Info:")).unwrap();
    let (_, title_end, _) = tab_span(&titles, info_idx);
    let close_col = title_end - 1;
    let count_before = state.dynamic_tabs.peer_info_tab_count();
    let handled = handle_tab_click(&mut state, u16::try_from(close_col).unwrap(), &titles);
    assert!(handled);
    assert_eq!(state.dynamic_tabs.peer_info_tab_count(), count_before - 1);
}

#[test]
fn test_tab_click_just_past_close_button_switches_instead() {
    // The trailing space after `[X]` is inside the tab but outside the close
    // hitbox, so it switches to the tab rather than closing it.
    let mut state = app_state_with_dm_messages("p1", 3);
    let titles = state.dynamic_tabs.all_titles();
    let dm_idx = titles.iter().position(|t| t.contains("[X]")).unwrap();
    let (_, title_end, _) = tab_span(&titles, dm_idx);
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    let handled = handle_tab_click(&mut state, u16::try_from(title_end).unwrap(), &titles);
    assert!(handled);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before);
    assert_eq!(state.active_tab, dm_idx);
}

#[test]
fn test_tab_click_close_active_tab_moves_focus_left() {
    let mut state = app_state_with_dm_messages("p1", 3);
    let titles = state.dynamic_tabs.all_titles();
    let dm_idx = titles.iter().position(|t| t.contains("[X]")).unwrap();
    let (_, title_end, _) = tab_span(&titles, dm_idx);
    state.active_tab = dm_idx;
    let handled = handle_tab_click(&mut state, u16::try_from(title_end - 1).unwrap(), &titles);
    assert!(handled);
    assert_eq!(state.active_tab, dm_idx - 1);
}

// ── handle_peer_row_click ─────────────────────────────────────────────

#[test]
fn test_peer_row_click_opens_dm_tab() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    // req_h=0: row_start=3, visual 0=Friends header, 1=No friends yet, 2=Discovered header, 3=first peer
    handle_peer_row_click(&mut state, 6, 0);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before + 1);

    p2p_app::db::reset_db_url();
}

#[test]
fn test_peer_row_click_finalizes_contacts_search() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("click-search.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = app_state_with_peers(3);
    state.active_tab = 1;
    state.contacts_all = state.contacts.clone();
    state.begin_contact_search();
    state.chat_input.insert_str("peer1");
    state.set_contact_search("peer1");
    assert_eq!(state.contacts.len(), 1);

    // req_h=0: visual 0=Friends header, 1=No friends yet, 2=Discovered header, 3=first peer => row 6
    state.chat_area_height = 20;
    assert!(handle_peer_row_click(&mut state, 6, 0));
    assert_eq!(
        state.dynamic_tabs.tab_index_to_content(state.active_tab),
        TabContent::Direct("peer1".to_string())
    );
    assert!(!state.is_searching_contacts());
    assert_eq!(state.contact_search, "peer1");
    assert_eq!(state.chat_input.lines().join("\n"), "");

    p2p_app::db::reset_db_url();
}

#[test]
fn test_peer_row_click_selects_correct_peer() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = app_state_with_peers(3);
    let peer_id = state.peers[1].peer_id.clone(); // second peer
    state.chat_area_height = 20;
    // req_h=0: visual 0=Friends header, 1=No friends yet, 2=Discovered header, 3=first peer, 4=second peer
    let handled = handle_peer_row_click(&mut state, 7, 0);
    assert!(handled);
    assert!(state.dm_messages.contains_key(&peer_id));

    p2p_app::db::reset_db_url();
}

#[test]
fn test_peer_row_click_out_of_bounds() {
    let mut state = app_state_with_peers(3);
    handle_peer_row_click(&mut state, 99, 0);
}

#[test]
fn test_peer_row_click_ignores_section_headers_and_empty_placeholders() {
    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    // req_h=0: row_start=3. visual 0=Friends header, 1=No friends yet placeholder.
    assert!(!handle_peer_row_click(&mut state, 3, 0));
    assert!(!handle_peer_row_click(&mut state, 4, 0));
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before);
}

#[test]
fn test_peer_row_click_opens_discovered_peer_after_friend_section() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dir = TempDir::new().unwrap();
    let db_path = _dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = app_state_with_peers(2);
    state.chat_area_height = 20;
    state.contacts[0].is_user = true;
    state.contacts[0].contact_id = "friend".to_string();
    let friend_peer = state.contacts[0].device_rows[0].peer_id.clone();
    state.contacts[1].is_user = false;
    state.contacts[1].contact_id = "discovered".to_string();
    let discovered_peer = state.contacts[1].device_rows[0].peer_id.clone();
    state.contacts_all = state.contacts.clone();

    // req_h=0, row_start=3:
    // visual 0 Friends header, 1 friend row, 2 Discovered header, 3 discovered row.
    assert!(handle_peer_row_click(&mut state, 4, 0));
    assert!(state.dm_messages.contains_key(&friend_peer));
    assert_eq!(
        state.dynamic_tabs.tab_index_to_content(state.active_tab),
        TabContent::Direct(friend_peer.clone())
    );

    assert!(handle_peer_row_click(&mut state, 6, 0));
    assert!(state.dm_messages.contains_key(&discovered_peer));
    assert_eq!(
        state.dynamic_tabs.tab_index_to_content(state.active_tab),
        TabContent::Direct(discovered_peer)
    );

    p2p_app::db::reset_db_url();
}

#[test]
fn test_peer_row_click_respects_scrolled_viewport() {
    let mut state = app_state_with_peers(30);
    state.chat_area_height = 18; // page height = 16 rows
    state.peer_selection = 25; // near bottom
    // Click a visible data row in the scrolled viewport; selection must land on
    // a valid plan row (not a section header) within range.
    let handled = handle_peer_row_click(&mut state, 5, 0);
    assert!(handled);
    assert!(state.peer_selection < 30);
}

#[test]
fn test_peer_row_click_accounts_for_friend_request_block_offset() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();

    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    // With a 3-row request block and empty Friends section, first peer is at row 9.
    let handled = handle_peer_row_click(&mut state, 9, 3);
    assert!(handled);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), 1);

    p2p_app::db::reset_db_url();
}

// ── handle_mouse_left_click ──────────────────────────────────────────────

#[test]
fn test_mouse_left_click_row_zero_routes_to_tab_click() {
    let mut state = test_app_state();
    handle_mouse_left_click(&mut state, 0, 0, false);
    assert_eq!(state.active_tab, 0);
}

#[test]
fn test_mouse_left_click_peers_tab_routes_to_peer_row_click() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    let dm_count_before = state.dynamic_tabs.dm_tab_count();

    // req_h=3 (empty requests block), header row 5, row_start 6,
    // visual 0=Friends header (6), 1=No friends yet (7), 2=Discovered header (8), 3=first peer (9)
    handle_mouse_left_click(&mut state, 9, 0, true);

    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before + 1);
}

#[test]
fn test_mouse_left_click_peers_header_toggles_sort() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut state = app_state_with_peers(3);
    state.terminal_width = 100;
    state.chat_area_height = 20;
    // Header sits at global row 2 + req_h(3)=5; clicking Name column toggles sort.
    let dm_count_before = state.dynamic_tabs.dm_tab_count();
    handle_mouse_left_click(&mut state, 5, 0, true);
    assert_eq!(state.dynamic_tabs.dm_tab_count(), dm_count_before);
    assert_eq!(state.peer_sort_column, 0);
    // Clicking the same header again toggles the direction.
    handle_mouse_left_click(&mut state, 5, 0, true);
    assert!(state.peer_sort_ascending);
    p2p_app::db::reset_db_url();
}

#[test]
fn test_peer_header_click_maps_each_column() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut state = app_state_with_peers(3);
    state.terminal_width = 100;
    state.chat_area_height = 20;
    // Resolve the real column geometry exactly as the click handler does (via
    // `peer_table_column_widths` + ratatui's Layout), then click one character
    // inside each column to verify the mapping. The geometry is recomputed for
    // every column because moving the sort indicator to the clicked column
    // widens it and shifts the following columns.
    for i in 0..4 {
        // Build the visible window exactly as the production click handler
        // does, from the canonical contact rows (not the raw peer deque).
        let plan_len = p2p_app::tui_helpers::contact_table_plan_len(
            &state.contacts,
            &state.expanded_contact_ids,
        );
        let rows = p2p_app::tui_helpers::contact_table_rows_range(
            &state.contacts,
            &state.expanded_contact_ids,
            0,
            plan_len,
        );
        let widths = p2p_app::tui_helpers::peer_table_column_widths(
            &rows,
            state.peer_sort_column,
            state.peer_sort_ascending,
        );
        let constraints: Vec<ratatui::layout::Constraint> = widths
            .iter()
            .map(|w| ratatui::layout::Constraint::Length(u16::try_from(*w).unwrap()))
            .collect();
        let width = u16::try_from(state.terminal_width).unwrap();
        let area = ratatui::layout::Rect::new(0, 0, width, 1);
        let inner = ratatui::widgets::Block::default()
            .borders(ratatui::widgets::Borders::ALL)
            .inner(area);
        let cols = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Horizontal)
            .constraints(constraints)
            .spacing(1)
            .split(inner);
        let c = *cols.get(i).unwrap();
        let x = c.x + 1; // one char inside the column
        handle_mouse_left_click(&mut state, 5, x, true);
        assert_eq!(state.peer_sort_column, i, "column {i} click at x={x}");
    }
}

#[test]
fn test_mouse_left_click_outside_content_area_is_noop() {
    let mut state = test_app_state();
    state.chat_area_height = 20;
    handle_mouse_left_click(&mut state, 1, 0, false);
    assert_eq!(state.popup, None);
}

#[test]
fn test_mouse_left_click_below_max_row_is_noop() {
    let mut state = test_app_state();
    state.chat_area_height = 20;
    handle_mouse_left_click(&mut state, 99, 0, false);
    assert_eq!(state.popup, None);
}

#[test]
fn test_peers_bottom_border_click_does_not_open_phantom_row() {
    let mut state = app_state_with_peers(3);
    state.chat_area_height = 20;
    let before = state.dynamic_tabs.dm_tab_count();
    // Rows 21 and 22 are the peers block's bottom border / the content chunk's
    // final row, not a peer data row.
    for row in 21..=22 {
        let handled = handle_mouse_left_click(&mut state, row, 0, true);
        assert!(!handled, "row {row} should be a no-op");
        assert_eq!(state.dynamic_tabs.dm_tab_count(), before);
    }
}

#[test]
fn test_groups_bottom_border_click_does_not_open_phantom_row() {
    let mut state = test_app_state();
    state.chat_area_height = 20;
    state.active_tab = 2; // Groups (no group tabs in the fresh state)
    for row in 21..=22 {
        let handled = handle_mouse_left_click(&mut state, row, 0, false);
        assert!(!handled, "row {row} should be a no-op");
    }
}

#[test]
fn test_message_click_opens_peer_info_tab() {
    let mut state = test_app_state();
    state.terminal_width = 1000;
    state.chat_area_height = 20;
    state.auto_scroll.chat = true;
    state.chat_scroll_offset = 0;
    state.messages.push_back(p2p_app::DisplayMessage {
        text: "hello from peer".to_string(),
        sender_peer_id: Some("peer-abc".to_string()),
    });

    // Row 2 is the first message row; with width 1000 it's a single line.
    let handled = handle_mouse_left_click(&mut state, 2, 0, false);

    assert!(handled);
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(matches!(
        content,
        p2p_app::tui_tabs::TabContent::PeerInfo(id) if id == "peer-abc"
    ));
}

#[test]
fn test_message_click_each_message_is_one_row() {
    // The chat renderer shows each message as a single (non-wrapped, clipped)
    // List item, so message N occupies exactly terminal row 2 + N regardless of
    // how long the message text is.
    let mut state = test_app_state();
    state.terminal_width = 20;
    state.chat_area_height = 20;
    state.auto_scroll.chat = true;
    state.chat_scroll_offset = 0;
    // First message is long, but the renderer does not wrap it.
    state.messages.push_back(p2p_app::DisplayMessage {
        text: "aaaaaaaaaaaaaaaaaaaa".to_string(),
        sender_peer_id: Some("peer-abc".to_string()),
    });
    state.messages.push_back(p2p_app::DisplayMessage {
        text: "short".to_string(),
        sender_peer_id: Some("peer-xyz".to_string()),
    });

    // Row 3 is the second message (one row per message, no wrapping).
    let handled = handle_mouse_left_click(&mut state, 3, 0, false);

    assert!(handled);
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(matches!(
        content,
        p2p_app::tui_tabs::TabContent::PeerInfo(id) if id == "peer-xyz"
    ));
}

#[test]
fn test_message_click_on_own_message_is_noop() {
    let mut state = test_app_state();
    state.terminal_width = 1000;
    state.chat_area_height = 20;
    state.auto_scroll.chat = true;
    state.chat_scroll_offset = 0;
    state.messages.push_back(p2p_app::DisplayMessage {
        text: "my own message".to_string(),
        sender_peer_id: None,
    });

    let handled = handle_mouse_left_click(&mut state, 2, 0, false);

    assert!(!handled);
    assert_eq!(state.dynamic_tabs.peer_info_tab_count(), 0);
}

#[test]
fn test_message_click_autoscroll_maps_to_first_visible_peer() {
    // 20 single-line messages, auto-scroll, height 10 -> top visible is index 10.
    let mut state = test_app_state();
    state.terminal_width = 100;
    state.chat_area_height = 10;
    state.auto_scroll.chat = true;
    state.chat_scroll_offset = 0;
    for i in 0..20 {
        let sender = if i % 2 == 0 {
            Some(format!("peer-{i}"))
        } else {
            None
        };
        state.messages.push_back(p2p_app::DisplayMessage {
            text: format!("msg {i}"),
            sender_peer_id: sender,
        });
    }

    // Row 2 is the first visible (top) message -> index 10 (peer-10).
    let handled = handle_mouse_left_click(&mut state, 2, 0, false);

    assert!(handled);
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(matches!(
        content,
        p2p_app::tui_tabs::TabContent::PeerInfo(id) if id == "peer-10"
    ));
}

// ── Settings peer rows ─────────────────────────────────────────────────

#[test]
fn test_settings_click_opens_connected_peer_info() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_dir, mut state) = settings_click_state();
    state.connected.on_peer_connected("peer-z".to_string());
    state.connected.on_peer_connected("peer-a".to_string());
    state.own_user_devices = vec![("device-a".to_string(), "bound at".to_string())];

    let (row, column) = settings_peer_row(&state, "peer-a", 0);
    let handled = handle_mouse_left_click(&mut state, row, column, false);

    assert!(handled);
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "peer-a"),
        "unexpected tab: {content:?}"
    );
    assert_eq!(state.dynamic_tabs.peer_info_tab_count(), 1);
    p2p_app::db::reset_db_url();
}

#[test]
fn test_settings_click_opens_bound_device_info() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_dir, mut state) = settings_click_state();
    state.own_user_devices = vec![
        ("device-z".to_string(), "later".to_string()),
        ("device-a".to_string(), "earlier".to_string()),
    ];

    let (row, column) = settings_peer_row(&state, "device-z", 0);
    let handled = handle_mouse_left_click(&mut state, row, column, false);

    assert!(handled);
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == "device-z"),
        "unexpected tab: {content:?}"
    );
    p2p_app::db::reset_db_url();
}

#[test]
fn test_settings_click_on_wrapped_peer_row_opens_peer_info() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_dir, mut state) = settings_click_state();
    let peer_id = "peer-wrap-target";
    p2p_app::set_peer_local_nickname(peer_id, "long-local-nickname1").unwrap();
    state.connected.on_peer_connected(peer_id.to_string());
    state.terminal_width = 30;

    let (row, column) = settings_peer_row(&state, peer_id, 1);
    let handled = handle_mouse_left_click(&mut state, row, column, false);

    assert!(handled, "continuation rows must be clickable");
    let content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    assert!(
        matches!(&content, TabContent::PeerInfo(id) if id == peer_id),
        "unexpected tab: {content:?}"
    );
    p2p_app::db::reset_db_url();
}

#[test]
fn test_settings_click_on_informational_row_is_noop() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_dir, mut state) = settings_click_state();
    let active = state.active_tab;
    state.connected.on_peer_connected("peer-a".to_string());

    let row = settings_info_row(&state, "Connected peers:");
    let terminal_width = u16::try_from(state.terminal_width).unwrap_or(u16::MAX);
    let (_, info_rect) = p2p_app::tui_render::settings_pane_rects(ratatui::layout::Rect::new(
        0,
        1,
        terminal_width,
        1,
    ));
    let handled = handle_mouse_left_click(&mut state, row, info_rect.x.saturating_add(2), false);

    assert!(!handled);
    assert_eq!(state.active_tab, active);
    assert_eq!(state.dynamic_tabs.peer_info_tab_count(), 0);
    p2p_app::db::reset_db_url();
}

// ── format_dm_messages_from_db ─────────────────────────────────────────

fn dm_msg(
    content: &str,
    peer_id: Option<&str>,
    sender_nickname: Option<&str>,
    created_at: &str,
) -> p2p_app::generated::models_queryable::Message {
    let dt = chrono::NaiveDateTime::parse_from_str(created_at, "%Y-%m-%d %H:%M:%S").unwrap();
    p2p_app::generated::models_queryable::Message {
        id: 0,
        created_at: dt,
        content: content.to_string(),
        peer_id: peer_id.map(String::from),
        topic: "test".to_string(),
        sent: 0,
        is_direct: 1,
        target_peer: Some("me".to_string()),
        msg_id: None,
        reply_to_json: None,
        sent_at: None,
        sender_nickname: sender_nickname.map(String::from),
        attachment_json: None,
        encrypted: 0,
        deleted_at: None,
        edited_at: None,
    }
}

#[test]
fn test_format_dm_messages_from_db_empty() {
    let (result, _, db_ids) =
        super::format_dm_messages_from_db(&[], "Me", &HashMap::new(), &HashMap::new());
    assert_eq!(result.len(), 0);
    assert_eq!(db_ids.len(), 0);
}

#[test]
fn test_format_dm_messages_from_db_outgoing() {
    let mut outgoing = dm_msg("hello", None, None, "2024-01-01 12:00:00");
    outgoing.id = 4;
    outgoing.sent = 1;
    let (result, _, db_ids) =
        super::format_dm_messages_from_db(&[outgoing], "Me", &HashMap::new(), &HashMap::new());
    assert_eq!(result.len(), 1);
    assert!(result[0].contains("[Me]"));
    assert!(result[0].contains("hello"));
    assert_eq!(db_ids, VecDeque::from([Some(4)]));
}

#[test]
fn test_format_dm_messages_from_db_prefers_the_stored_signed_nickname() {
    // A DM row carries the sender's nickname at send time. The TUI must show
    // that signed name (like the broadcast/group tabs and Flutter's
    // `messageSenderLabel`) instead of the peer's current live nickname.
    let messages = [dm_msg(
        "hi",
        Some("peer-abc"),
        Some("Signed Alice"),
        "2024-01-01 12:00:00",
    )];
    let local = HashMap::from([("peer-abc".to_string(), "Renamed Alice".to_string())]);
    let (result, _, _) =
        super::format_dm_messages_from_db(&messages, "Me", &local, &HashMap::new());
    assert!(
        result[0].contains("[Signed Alice]"),
        "stored nickname must win over the live map: {}",
        result[0]
    );
    assert!(!result[0].contains("Renamed Alice"));
}

#[test]
fn test_format_dm_messages_from_db_incoming_uses_display_name() {
    let messages = [dm_msg("hi", Some("peer-abc"), None, "2024-01-01 12:00:00")];
    let local = HashMap::from([("peer-abc".to_string(), "Alice".to_string())]);
    let (result, _, db_ids) =
        super::format_dm_messages_from_db(&messages, "Me", &local, &HashMap::new());
    assert!(result[0].contains("[Alice]"));
    assert!(result[0].contains("hi"));
    assert_eq!(db_ids, VecDeque::from([None]));
}

#[test]
fn test_format_dm_messages_from_db_keeps_chronological_order() {
    // load_direct_messages returns oldest-first, so the formatter must push in
    // order (no reverse) to match live messages appended with push_back. The
    // tail of the deque must be the newest row, which is what auto-scroll shows.
    let messages = vec![
        dm_msg("first", Some("p1"), None, "2024-01-01 12:00:00"),
        dm_msg("second", Some("p1"), None, "2024-01-01 12:00:01"),
    ];
    let (result, _, db_ids) =
        super::format_dm_messages_from_db(&messages, "Me", &HashMap::new(), &HashMap::new());
    assert_eq!(result.len(), 2);
    assert_eq!(db_ids, VecDeque::from([None, None]));
    assert!(
        result[0].contains("first"),
        "oldest row stays at the head of the transcript"
    );
    assert!(
        result[1].contains("second"),
        "newest row stays at the tail, where auto-scroll lands"
    );
}

#[test]
fn test_format_dm_messages_from_db_self_nick_override() {
    let messages = [dm_msg("my msg", None, None, "2024-01-01 12:00:00")];
    let (result, _, _) = super::format_dm_messages_from_db(
        &messages,
        "CustomNick",
        &HashMap::new(),
        &HashMap::new(),
    );
    assert!(result[0].contains("[CustomNick]"));
    assert!(result[0].contains("my msg"));
}

#[test]
fn test_format_dm_messages_from_db_renders_attachment_chip() {
    let mut msg = dm_msg("", None, None, "2024-01-01 12:00:00");
    msg.attachment_json = Some(
        "{\"file_id\":\"aabb\",\"name\":\"notes.txt\",\"size\":2048,\"mime\":null}".to_string(),
    );
    let (result, _, _) =
        super::format_dm_messages_from_db(&[msg], "Me", &HashMap::new(), &HashMap::new());
    assert!(
        result[0].contains("[file] notes.txt (2 KiB)"),
        "attachment-only row must still show the chip: {}",
        result[0]
    );
}

#[test]
fn test_format_dm_messages_from_db_restores_quote_and_wire_id() {
    let mut msg = dm_msg(
        "reply body",
        Some("p1"),
        Some("Alice"),
        "2024-01-01 12:00:00",
    );
    msg.msg_id = Some("dm-reply".to_string());
    msg.reply_to_json = p2p_app::reply::encode(&p2p_app::ReplyRef::new(
        "dm-original".to_string(),
        "Bob (abc)".to_string(),
        "earlier text",
    ));
    let (messages, ids, _) =
        super::format_dm_messages_from_db(&[msg], "Me", &HashMap::new(), &HashMap::new());
    assert_eq!(ids, VecDeque::from([Some("dm-reply".to_string())]));
    assert!(
        messages[0].starts_with("↳ Bob (abc): earlier text\n"),
        "reloaded rows render the stored snapshot: {}",
        messages[0]
    );
    assert!(messages[0].contains("reply body"));
}

fn group_msg(
    id: i32,
    sent: i32,
    content: &str,
    peer_id: Option<&str>,
    created_at: &str,
) -> p2p_app::generated::models_queryable::GroupMessage {
    p2p_app::generated::models_queryable::GroupMessage {
        id,
        created_at: chrono::NaiveDateTime::parse_from_str(created_at, "%Y-%m-%d %H:%M:%S").unwrap(),
        group_id: "g1".to_string(),
        content: content.to_string(),
        peer_id: peer_id.map(String::from),
        sent,
        msg_id: None,
        reply_to_json: None,
        sent_at: None,
        sender_nickname: None,
        attachment_json: None,
        deleted_at: None,
        edited_at: None,
    }
}

#[test]
fn test_format_dm_messages_from_db_restores_edit_marker() {
    let mut edited = dm_msg("edited body", Some("p2"), None, "2024-01-01 12:00:00");
    edited.edited_at = Some(1_700_000_000.0);
    let (messages, _, _) =
        super::format_dm_messages_from_db(&[edited], "Me", &HashMap::new(), &HashMap::new());
    assert!(messages[0].ends_with("edited body (edited)"));
}

#[test]
fn test_format_dm_messages_from_db_restores_encrypted_marker() {
    let mut sealed = dm_msg("ciphertext", Some("p2"), None, "2024-01-01 12:00:00");
    sealed.encrypted = 1;
    sealed.edited_at = Some(1_700_000_000.0);
    let (messages, ids, _) =
        super::format_dm_messages_from_db(&[sealed], "Me", &HashMap::new(), &HashMap::new());
    assert!(
        messages[0].contains(&format!(
            "{}ciphertext (edited)",
            p2p_app::e2e::TUI_ENCRYPTED_MARKER
        )),
        "reloaded sealed DM keeps its marker and wire id: {}",
        messages[0]
    );
    assert_eq!(ids, VecDeque::from([None]));
}

#[test]
fn test_format_group_messages_from_db_keeps_db_ids_aligned() {
    let newest_first = vec![
        group_msg(22, 0, "theirs", Some("p2"), "2024-01-01 12:00:01"),
        group_msg(21, 1, "mine", None, "2024-01-01 12:00:00"),
    ];
    let (messages, ids, peer_ids, db_ids) =
        super::format_group_messages_from_db(&newest_first, &HashMap::new(), &HashMap::new(), "Me");
    assert_eq!(messages.len(), 2);
    assert_eq!(db_ids, VecDeque::from([Some(21), None]));
    assert_eq!(ids, VecDeque::from([None, None]));
    assert_eq!(peer_ids, VecDeque::from([None, Some("p2".to_string())]));
    assert!(messages[0].contains("mine"));
    assert!(messages[1].contains("theirs"));
}

#[test]
fn test_format_group_messages_from_db_restores_edit_marker() {
    let mut edited = group_msg(23, 1, "edited body", None, "2024-01-01 12:00:00");
    edited.edited_at = Some(1_700_000_000.0);
    let (messages, _, _, _) =
        super::format_group_messages_from_db(&[edited], &HashMap::new(), &HashMap::new(), "Me");
    assert!(messages[0].ends_with("edited body (edited)"));
}

// ── load_dm_messages ───────────────────────────────────────────────────

#[test]
fn test_merge_dm_history_keeps_db_rows_and_appends_only_new_live_rows() {
    let db = (
        VecDeque::from(["old history".to_string(), "2024-01-01 shared".to_string()]),
        VecDeque::from([Some("db-1".to_string()), Some("shared-id".to_string())]),
        VecDeque::from([Some(1), None]),
    );
    let live = (
        VecDeque::from([
            "live before load".to_string(),
            "12:00 [Peer] shared".to_string(),
            "nickname-only control".to_string(),
        ]),
        VecDeque::from([
            Some("live-2".to_string()),
            Some("shared-id".to_string()),
            None,
        ]),
        VecDeque::from([None, None, None]),
    );

    let (messages, ids, db_ids) = super::merge_dm_history(db, live);
    assert_eq!(
        messages,
        VecDeque::from([
            "old history".to_string(),
            "2024-01-01 shared".to_string(),
            "live before load".to_string(),
        ])
    );
    assert_eq!(
        ids,
        VecDeque::from([
            Some("db-1".to_string()),
            Some("shared-id".to_string()),
            Some("live-2".to_string()),
        ])
    );
    assert_eq!(db_ids, VecDeque::from([Some(1), None, None]));
}

/// A live DM that arrives before the tab is opened creates the transcript
/// queues but not the history marker. Loading must still pull persisted rows
/// and merge the live one in exactly once.
#[test]
fn test_load_dm_messages_merges_persisted_history_with_live_rows() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("dm-history.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    p2p_app::messages::save_message_with_meta(
        "persisted line",
        None,
        "chat",
        true,
        Some("peer-history"),
        p2p_app::messages::MessageMeta {
            msg_id: Some("persisted-1".to_string()),
            ..p2p_app::messages::MessageMeta::default()
        },
    )
    .unwrap();

    let mut state = test_app_state();
    // Mirror `apply_dm_to_state`: a live DM populates the three queues but
    // leaves `dm_history_loaded` unset.
    state.dm_messages.insert(
        "peer-history".to_string(),
        VecDeque::from(["live line".to_string()]),
    );
    state.dm_message_ids.insert(
        "peer-history".to_string(),
        VecDeque::from([Some("live-2".to_string())]),
    );
    state
        .dm_message_db_ids
        .insert("peer-history".to_string(), VecDeque::from([None]));

    load_dm_messages(&mut state, "peer-history");
    let lines = state.dm_messages.get("peer-history").unwrap();
    assert_eq!(lines.len(), 2, "persisted history and the live row coexist");
    assert!(lines[0].contains("persisted line"));
    assert_eq!(lines[1], "live line");
    assert!(state.dm_history_loaded.contains("peer-history"));

    // A second open must not duplicate either row.
    load_dm_messages(&mut state, "peer-history");
    assert_eq!(state.dm_messages.get("peer-history").unwrap().len(), 2);
    p2p_app::db::reset_db_url();
}

#[test]
fn test_load_dm_messages_existing_no_scroll_state_initializes_scroll() {
    let mut state = app_state_with_dm_messages("peer-s", 5);
    // Remove scroll state to trigger the else-if branch
    state.dm_scroll_state.remove("peer-s");
    // A transcript seeded without the new DB-id queue (or with a shorter one)
    // gets padded to the same length: unknown rows stay non-deletable.
    state
        .dm_message_db_ids
        .insert("peer-s".to_string(), VecDeque::from([None, None]));
    load_dm_messages(&mut state, "peer-s");
    let (offset, auto) = state.dm_scroll_state.get("peer-s").unwrap();
    assert_eq!(*offset, 5);
    assert!(*auto);
    assert_eq!(state.dm_message_db_ids["peer-s"].len(), 5);
    assert!(
        state.dm_message_db_ids["peer-s"]
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(
        state.last_sent_message(&p2p_app::tui_tabs::TabContent::Direct("peer-s".into())),
        None
    );
}

// ── Shares tab click-to-select ─────────────────────────────────────────

fn app_state_with_shares(count: usize) -> AppState {
    let mut state = test_app_state();
    state.shares = (0..count)
        .map(|i| p2p_app::shares::Share {
            share_id: format!("share-{i}"),
            owner_user_id: "owner".to_string(),
            name: format!("Share {i}"),
            kind: p2p_app::shares::ShareKind::Private,
            public_write: false,
            local_root: None,
            revision: 1,
            manifest: None,
        })
        .collect();
    state.chat_area_height = 20;
    // Mirror the render loop: the 40/60 split gives the list pane 40 columns.
    state.terminal_width = 100;
    state.active_tab = (0..state.dynamic_tabs.total_tab_count())
        .find(|&idx| {
            matches!(
                state.dynamic_tabs.tab_index_to_content(idx),
                p2p_app::tui_tabs::TabContent::Shares
            )
        })
        .expect("Shares tab present");
    state
}

#[test]
fn test_share_row_click_selects_clicked_share() {
    let mut state = app_state_with_shares(3);
    // Data rows begin at global row 2 (tab bar + block border).
    assert!(handle_mouse_left_click(&mut state, 2, 1, false));
    assert_eq!(state.share_selection, 0);
    assert!(handle_mouse_left_click(&mut state, 4, 1, false));
    assert_eq!(state.share_selection, 2);
}

#[test]
fn test_share_row_click_ignores_border_and_out_of_range() {
    let mut state = app_state_with_shares(3);
    state.share_selection = 1;
    // Row 1 is the block border; row 5 maps past the three shares.
    assert!(!handle_mouse_left_click(&mut state, 1, 1, false));
    assert_eq!(state.share_selection, 1);
    assert!(!handle_mouse_left_click(&mut state, 5, 1, false));
    assert_eq!(state.share_selection, 1);
}

#[test]
fn test_share_row_click_empty_list_noop() {
    let mut state = app_state_with_shares(0);
    assert!(!handle_mouse_left_click(&mut state, 2, 1, false));
    assert_eq!(state.share_selection, 0);
}

#[test]
fn test_share_row_click_ignores_detail_pane() {
    let mut state = app_state_with_shares(3);
    state.share_selection = 1;
    // The detail pane begins at column 40; clicking there must not select.
    assert!(!handle_mouse_left_click(&mut state, 2, 60, false));
    assert_eq!(state.share_selection, 1);
}
