pub use super::dm_message_load::load_dm_messages;
#[cfg(test)]
pub(super) use super::dm_message_load::{format_dm_messages_from_db, merge_dm_history};
#[cfg(test)]
pub(super) use super::group_message_load::format_group_messages_from_db;
pub use super::group_message_load::load_group_messages_for;
use super::settings_actions::handle_settings_row_click;
use super::share_actions::click::handle_share_row_click;
use super::state::AppState;
use super::state::trim_history;
use p2p_app::p2plog_debug;
use p2p_app::types::MAX_DM_HISTORY;
use std::collections::{HashMap, HashSet, VecDeque};

/// Handles tab bar clicks and close button.
///
/// Mirrors how ratatui's `Tabs` widget lays a bar out: every tab renders as
/// `" " + title + " "`, and a `"|"` divider is drawn *between* tabs only. The
/// close button `[X]` occupies the last three display columns of a removable
/// title. Widths are measured in terminal columns (not UTF-8 bytes) so wide
/// glyphs in a title don't shift the hitboxes.
fn handle_tab_click(state: &mut AppState, mouse_column: u16, tab_titles: &[String]) -> bool {
    use unicode_width::UnicodeWidthStr;

    let click_col = usize::from(mouse_column);
    let mut col_pos: usize = 0;
    for (idx, title) in tab_titles.iter().enumerate() {
        // " " + title + " "; the divider column after it is owned by neither tab.
        let title_end = col_pos
            .saturating_add(1)
            .saturating_add(title.as_str().width());
        let tab_end = title_end.saturating_add(1);
        if click_col >= col_pos && click_col < tab_end {
            let close_start = title_end.saturating_sub(3);
            if title.contains("[X]") && click_col >= close_start && click_col < title_end {
                let tab_content = state.dynamic_tabs.tab_index_to_content(idx);
                state.close_dynamic_tab(&tab_content);
                return true;
            }
            if idx != state.active_tab {
                state.switch_to_tab(idx);
                state.chat_scroll_offset = 0;
                p2plog_debug(format!(
                    "Switched to tab {} via mouse click",
                    state.active_tab
                ));
                return true;
            }
            return false;
        }
        col_pos = tab_end.saturating_add(1);
    }
    false
}

/// The three parallel queues that make up one DM transcript: display lines,
/// wire ids (for replies/receipts) and DB row ids (for local deletion).
/// Handles peer row clicks in the Contacts tab
pub(in crate::tui) use super::peer_row_click::handle_peer_row_click;

/// Open a group chat: load its history, add (or focus) its tab.
pub fn open_group_chat(state: &mut AppState, group_id: &str, display_name: &str) {
    load_group_messages_for(state, group_id);
    let tab_idx = state
        .dynamic_tabs
        .add_group_tab(group_id.to_string(), display_name.to_string());
    state.switch_to_tab(tab_idx);
}

/// Handles group row clicks in the Groups tab
fn handle_group_row_click(state: &mut AppState, row: u16) -> bool {
    if state.group_summaries.is_empty() {
        return false;
    }
    // Data rows start at global row 2 (tab bar + block border). The viewport
    // matches render_groups_content: `area.height - 3` (2 borders + 1 hint)
    // where the content chunk is `chat_area_height + 2`.
    let page_height = state.chat_area_height.saturating_sub(1).max(1);
    let selected = state
        .group_selection
        .min(state.group_summaries.len().saturating_sub(1));
    let (start, _end) = p2p_app::tui_helpers::peer_table_visible_range(
        0,
        Some(selected),
        state.group_summaries.len(),
        page_height,
    );
    let group_row = start.saturating_add(usize::from(row).saturating_sub(2));
    if group_row < state.group_summaries.len()
        && let Some(g) = state.group_summaries.get(group_row)
    {
        let group_id = g.group.group_id.clone();
        let display_name = g.group.display_name.clone();
        state.group_selection = group_row;
        open_group_chat(state, &group_id, &display_name);
        p2plog_debug(format!("Opened group via mouse: {display_name}"));
        return true;
    }
    false
}

/// Handles message row clicks in the Chat / DM tabs, opening the
/// sender's Peer Info tab. (Log lines have no sender, so they are a no-op.)
use super::message_click::handle_message_click;

/// Handles left mouse button clicks
pub fn handle_mouse_left_click(
    state: &mut AppState,
    mouse_row: u16,
    mouse_column: u16,
    is_peers_tab: bool,
) -> bool {
    if mouse_row == 0 {
        let tab_titles = state.dynamic_tabs.all_titles();
        return handle_tab_click(state, mouse_column, &tab_titles);
    }
    let tab_content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    let is_groups_tab = matches!(tab_content, p2p_app::tui_tabs::TabContent::Groups);
    // The peers table and groups list reserve the bottom row of the content
    // chunk for a hint, so their block's bottom border sits one row higher than
    // the full-height message panes'. Clicks on that border must not land on a
    // phantom trailing row.
    let max_row = if is_peers_tab || is_groups_tab {
        state.chat_area_height
    } else {
        state.chat_area_height.saturating_add(1)
    };
    let is_shares_tab = matches!(tab_content, p2p_app::tui_tabs::TabContent::Shares);
    let is_settings_tab = matches!(tab_content, p2p_app::tui_tabs::TabContent::Settings);
    let clickable = is_peers_tab
        || is_groups_tab
        || is_shares_tab
        || is_settings_tab
        || matches!(
            tab_content,
            p2p_app::tui_tabs::TabContent::Chat
                | p2p_app::tui_tabs::TabContent::Log
                | p2p_app::tui_tabs::TabContent::Direct(_)
                | p2p_app::tui_tabs::TabContent::GroupChat(_)
        );
    if clickable && mouse_row > 1 && usize::from(mouse_row) <= max_row {
        if is_peers_tab {
            let pending = state.pending_friend_request_count();
            let req_h = p2p_app::tui_helpers::contacts_requests_block_height(
                u16::try_from(state.chat_area_height.saturating_add(2)).unwrap_or(u16::MAX),
                pending,
                1,
            );
            // The peers view is a table; the row just inside the border is the
            // header (shifted down when friend requests are shown).
            let header_row = 2u16.saturating_add(req_h);
            if mouse_row == header_row {
                return handle_peer_header_click(state, mouse_column, req_h);
            }
            if mouse_row > header_row {
                return handle_peer_row_click(state, mouse_row, req_h);
            }
            return false;
        }
        if is_groups_tab {
            return handle_group_row_click(state, mouse_row);
        }
        if is_shares_tab {
            return handle_share_row_click(state, mouse_row, mouse_column);
        }
        if is_settings_tab {
            return handle_settings_row_click(state, mouse_row, mouse_column);
        }
        return handle_message_click(state, mouse_row, &tab_content);
    }
    false
}

/// Handles a click on the peers-table header, mapping the column under the
/// cursor to a sort column (mirroring Flutter's `_PeerList` header tap).
fn handle_peer_header_click(state: &mut AppState, column: u16, req_h: u16) -> bool {
    // Resolve the column geometry with ratatui's own `Layout` so the sort
    // column matches exactly what the `Table` widget rendered: the columns are
    // sized to fit their longest header/cell (`peer_table_column_widths`) over
    // the same visible window the renderer materializes, with the same block
    // borders and `column_spacing`.
    let page_height = state
        .chat_area_height
        .saturating_sub(2)
        .saturating_sub(usize::from(req_h))
        .max(1);
    let plan_len =
        p2p_app::tui_helpers::contact_table_plan_len(&state.contacts, &state.expanded_contact_ids);
    let friend_plan_len = p2p_app::tui_helpers::contact_table_friends_plan_len(
        &state.contacts,
        &state.expanded_contact_ids,
    );
    let discovered_plan_len = plan_len.saturating_sub(friend_plan_len);
    let visual_total =
        p2p_app::tui_helpers::contacts_visual_row_count(friend_plan_len, discovered_plan_len);
    let selected_plan = state.peer_selection.min(plan_len.saturating_sub(1));
    let selected_visual =
        p2p_app::tui_helpers::contacts_plan_to_visual(selected_plan, friend_plan_len);
    let (start, end) = p2p_app::tui_helpers::peer_table_visible_range(
        state.peer_table_offset,
        Some(selected_visual),
        visual_total,
        page_height,
    );
    let rows: Vec<_> = (start..end)
        .filter_map(|visual_idx| {
            let plan_idx = p2p_app::tui_helpers::contacts_visual_to_plan(
                visual_idx,
                friend_plan_len,
                discovered_plan_len,
            )?;
            let plan = p2p_app::tui_helpers::contact_table_plan(
                &state.contacts,
                &state.expanded_contact_ids,
            );
            let row_ref = *plan.get(plan_idx)?;
            Some(p2p_app::tui_helpers::contact_table_row(
                &state.contacts,
                &state.expanded_contact_ids,
                row_ref,
            ))
        })
        .collect();
    let widths = p2p_app::tui_helpers::peer_table_column_widths(
        &rows,
        state.peer_sort_column,
        state.peer_sort_ascending,
    );
    let constraints: Vec<ratatui::layout::Constraint> = widths
        .into_iter()
        .map(|w| ratatui::layout::Constraint::Length(u16::try_from(w).unwrap_or(u16::MAX)))
        .collect();
    let width = u16::try_from(state.terminal_width.max(1)).unwrap_or(u16::MAX);
    let area = ratatui::layout::Rect::new(0, 0, width, 1);
    let inner = ratatui::widgets::Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .inner(area);
    let cols = ratatui::layout::Layout::default()
        .direction(ratatui::layout::Direction::Horizontal)
        .constraints(constraints)
        .spacing(1)
        .split(inner);
    let col = if column < cols.first().map_or(0, |c| c.x) {
        0
    } else {
        // The first column whose right edge is past the click; a click in the
        // 1-char gap between columns resolves to the column that follows it.
        cols.iter()
            .position(|c| column < c.x.saturating_add(c.width))
            .unwrap_or(4)
    };
    if state.peer_sort_column == col {
        state.peer_sort_ascending = !state.peer_sort_ascending;
    } else {
        state.peer_sort_column = col;
        state.peer_sort_ascending = false;
    }
    state.resort_peers();
    p2plog_debug(format!(
        "Sorted peers by column {col} ascending={}",
        state.peer_sort_ascending
    ));
    true
}

#[cfg(test)]
#[path = "../../../tests/unit/unit_bin_tui_click_handlers.rs"]
mod tests;
