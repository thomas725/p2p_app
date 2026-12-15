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
type FormattedDmMessages = (
    VecDeque<String>,
    VecDeque<Option<String>>,
    VecDeque<Option<i32>>,
);

/// Pure: formats DB messages into display-ready strings for a DM chat.
///
/// `load_direct_messages` returns chronological (oldest-first) rows, so they are
/// pushed in order — live DMs are appended with `push_back` too, keeping one
/// oldest→newest transcript across reloads and live updates. (By contrast the
/// broadcast/group loaders return newest-first and their formatters reverse.)
/// Separated from the DB call so it can be unit-tested without a database.
fn format_dm_messages_from_db(
    db_messages: &[p2p_app::generated::models_queryable::Message],
    self_nick_for_peer: &str,
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
) -> FormattedDmMessages {
    let mut messages = VecDeque::new();
    let mut message_ids = VecDeque::new();
    let mut message_db_ids = VecDeque::new();
    for msg in db_messages {
        let ts = p2p_app::format_peer_datetime(msg.created_at);
        let sender = p2p_app::transcript::sender_tag(
            msg.sender_nickname.as_deref(),
            msg.peer_id.as_deref(),
            local_nicknames,
            received_nicknames,
            self_nick_for_peer,
        );
        let body = p2p_app::files::render_stored_display_body(
            &msg.content,
            msg.attachment_json.as_deref(),
            msg.edited_at.is_some(),
        );
        // The live path marks a sealed DM at the body; the persisted flag must
        // make a reload (or a restart) render the same line.
        let body = p2p_app::e2e::mark_encrypted(body, msg.encrypted != 0);
        let reply = msg
            .reply_to_json
            .as_deref()
            .and_then(p2p_app::reply::decode);
        messages.push_back(p2p_app::transcript::render(
            &ts,
            None,
            &sender,
            &body,
            reply.as_ref(),
        ));
        message_ids.push_back(msg.msg_id.clone());
        message_db_ids.push_back((msg.sent == 1).then_some(msg.id));
    }
    (messages, message_ids, message_db_ids)
}

/// Merge live rows that arrived before the DB snapshot into the loaded history.
///
/// The DB is authoritative: a live row whose wire id is already in the snapshot
/// is dropped so a message received just before opening the tab is not shown
/// twice. Live rows without a wire id are nickname-only/control DMs, which never
/// enter the transcript. Order stays oldest→newest: DB rows first, then any
/// live row the snapshot did not contain.
fn merge_dm_history(db: FormattedDmMessages, live: FormattedDmMessages) -> FormattedDmMessages {
    let (mut messages, mut ids, mut db_ids) = db;
    let (live_messages, live_ids, live_db_ids) = live;
    let db_wire_ids: HashSet<String> = ids.iter().flatten().cloned().collect();
    for ((text, wire_id), db_id) in live_messages.into_iter().zip(live_ids).zip(live_db_ids) {
        let Some(wire_id) = wire_id else {
            continue;
        };
        if db_wire_ids.contains(wire_id.as_str()) {
            continue;
        }
        messages.push_back(text);
        ids.push_back(Some(wire_id));
        db_ids.push_back(db_id);
    }
    trim_history(&mut messages, MAX_DM_HISTORY);
    trim_history(&mut ids, MAX_DM_HISTORY);
    trim_history(&mut db_ids, MAX_DM_HISTORY);
    (messages, ids, db_ids)
}

/// Loads DM messages from database for a peer
pub fn load_dm_messages(state: &mut AppState, peer_id: &str) {
    if state.dm_history_loaded.contains(peer_id) {
        // A transcript opened before the DB-id queues existed (or seeded by a
        // test helper) must still be aligned: unknown rows are not deletable.
        let msg_count = state.dm_messages.get(peer_id).map_or(0, VecDeque::len);
        let ids = state
            .dm_message_db_ids
            .entry(peer_id.to_string())
            .or_default();
        let original_len = ids.len();
        while ids.len() < msg_count {
            ids.push_back(None);
        }
        trim_history(ids, MAX_DM_HISTORY);
        if ids.len() != original_len {
            state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(
                peer_id.to_string(),
            ));
        }
        if !state.dm_scroll_state.contains_key(peer_id) {
            state
                .dm_scroll_state
                .insert(peer_id.to_string(), (msg_count, true));
        }
        return;
    }
    let Ok(db_messages) = p2p_app::load_direct_messages(peer_id, MAX_DM_HISTORY) else {
        return;
    };
    let self_nick_for_peer = state
        .self_nicknames_for_peers
        .get(peer_id)
        .cloned()
        .unwrap_or_else(|| state.own_nickname.clone());
    let from_db = format_dm_messages_from_db(
        &db_messages,
        &self_nick_for_peer,
        &state.local_nicknames,
        &state.received_nicknames,
    );
    // A live DM may have populated the queues before the tab was opened. Take
    // them only after the DB query succeeded so a failed load cannot lose them.
    let live = (
        state.dm_messages.remove(peer_id).unwrap_or_default(),
        state.dm_message_ids.remove(peer_id).unwrap_or_default(),
        state.dm_message_db_ids.remove(peer_id).unwrap_or_default(),
    );
    let (messages, message_ids, message_db_ids) = merge_dm_history(from_db, live);
    p2p_app::reactions::hydrate_into(&mut state.reactions, message_ids.iter().cloned());
    state.dm_history_loaded.insert(peer_id.to_string());
    state.dm_messages.insert(peer_id.to_string(), messages);
    state
        .dm_message_ids
        .insert(peer_id.to_string(), message_ids);
    state
        .dm_message_db_ids
        .insert(peer_id.to_string(), message_db_ids);
    state
        .invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()));
    let msg_count = state.dm_messages.get(peer_id).map_or(0, VecDeque::len);
    state
        .dm_scroll_state
        .entry(peer_id.to_string())
        .or_insert((msg_count, true));
    p2plog_debug(format!("Loaded {msg_count} DM messages for {peer_id}"));
}

type FormattedGroupMessages = (
    VecDeque<String>,
    VecDeque<Option<String>>,
    VecDeque<Option<String>>,
    VecDeque<Option<i32>>,
);

/// Pure: formats DB messages into display-ready strings for a group chat.
///
/// The database returns newest-first; we reverse to chronological order.
fn format_group_messages_from_db(
    db_messages: &[p2p_app::generated::models_queryable::GroupMessage],
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
    own_nickname: &str,
) -> FormattedGroupMessages {
    let mut messages = VecDeque::new();
    let mut message_ids = VecDeque::new();
    let mut peer_ids = VecDeque::new();
    let mut message_db_ids = VecDeque::new();
    for msg in db_messages.iter().rev() {
        let ts = p2p_app::format_peer_datetime(msg.created_at);
        let sender = p2p_app::transcript::sender_tag(
            msg.sender_nickname.as_deref(),
            msg.peer_id.as_deref(),
            local_nicknames,
            received_nicknames,
            own_nickname,
        );
        let body = p2p_app::files::render_stored_display_body(
            &msg.content,
            msg.attachment_json.as_deref(),
            msg.edited_at.is_some(),
        );
        let reply = msg
            .reply_to_json
            .as_deref()
            .and_then(p2p_app::reply::decode);
        messages.push_back(p2p_app::transcript::render(
            &ts,
            None,
            &sender,
            &body,
            reply.as_ref(),
        ));
        message_ids.push_back(msg.msg_id.clone());
        peer_ids.push_back(msg.peer_id.clone());
        message_db_ids.push_back((msg.sent == 1).then_some(msg.id));
    }
    (messages, message_ids, peer_ids, message_db_ids)
}

/// Load a group's message history from the database into state.
///
/// The database is the single source of truth for incoming group messages (the
/// swarm handler persists them centrally), so opening a chat always reloads the
/// map from the DB; live messages are then appended on top while the tab stays
/// open. Replacing on every open avoids duplicate re-deliveries.
pub fn load_group_messages_for(state: &mut AppState, group_id: &str) {
    if let Ok(db_messages) = p2p_app::groups::load_group_messages(group_id, MAX_DM_HISTORY) {
        let (messages, message_ids, peer_ids, message_db_ids) = format_group_messages_from_db(
            &db_messages,
            &state.local_nicknames,
            &state.received_nicknames,
            &state.own_nickname,
        );
        p2p_app::reactions::hydrate_into(&mut state.reactions, message_ids.iter().cloned());
        // Opening a group replaces every aligned queue, so a reloaded history
        // never mixes stale ids with the fresh rows (US-005).
        state.group_messages.insert(group_id.to_string(), messages);
        state
            .group_message_ids
            .insert(group_id.to_string(), message_ids);
        state
            .group_message_db_ids
            .insert(group_id.to_string(), message_db_ids);
        state
            .group_message_peer_ids
            .insert(group_id.to_string(), peer_ids);
        state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::GroupChat(
            group_id.to_string(),
        ));
        let msg_count = db_messages.len();
        state
            .group_scroll_state
            .insert(group_id.to_string(), (msg_count, true));
        p2plog_debug(format!("Loaded {msg_count} messages for group {group_id}"));
    }
}

/// Handles peer row clicks in the Contacts tab
fn handle_peer_row_click(state: &mut AppState, row: u16, req_h: u16) -> bool {
    if state.contacts.is_empty() {
        return false;
    }
    // Map the clicked screen row to a visual row (including section headers),
    // then to the underlying plan row. Section headers are non-selectable.
    let plan =
        p2p_app::tui_helpers::contact_table_plan(&state.contacts, &state.expanded_contact_ids);
    let friend_plan_len = p2p_app::tui_helpers::contact_table_friends_plan_len(
        &state.contacts,
        &state.expanded_contact_ids,
    );
    let discovered_plan_len = plan.len().saturating_sub(friend_plan_len);
    let visual_total =
        p2p_app::tui_helpers::contacts_visual_row_count(friend_plan_len, discovered_plan_len);
    let page_height = state
        .chat_area_height
        .saturating_sub(2)
        .saturating_sub(usize::from(req_h))
        .max(1);
    let selected_plan = state.peer_selection.min(plan.len().saturating_sub(1));
    let selected_visual =
        p2p_app::tui_helpers::contacts_plan_to_visual(selected_plan, friend_plan_len);
    let (start, _end) = p2p_app::tui_helpers::peer_table_visible_range(
        state.peer_table_offset,
        Some(selected_visual),
        visual_total,
        page_height,
    );
    let row_start = 3u16.saturating_add(req_h);
    let visual_row = start.saturating_add(usize::from(row).saturating_sub(usize::from(row_start)));
    let Some(plan_idx) = p2p_app::tui_helpers::contacts_visual_to_plan(
        visual_row,
        friend_plan_len,
        discovered_plan_len,
    ) else {
        return false;
    };
    if let Some(contact_row) = plan.get(plan_idx)
        && let Some(peer_id) = contact_row.peer_id(&state.contacts)
    {
        let peer_id = peer_id.to_string();
        state.peer_selection = plan_idx;
        load_dm_messages(state, &peer_id);
        let tab_idx = state.open_dm_tab(&peer_id);
        state.switch_to_tab(tab_idx);
        p2plog_debug(format!("Opened DM with peer via mouse: {peer_id}"));
        return true;
    }
    false
}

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
fn handle_message_click(
    state: &mut AppState,
    mouse_row: u16,
    tab_content: &p2p_app::tui_tabs::TabContent,
) -> bool {
    match tab_content {
        p2p_app::tui_tabs::TabContent::GroupChat(group_id) => {
            let Some(strings) = state.group_messages.get(group_id) else {
                return false;
            };
            if strings.is_empty() {
                return false;
            }
            let usable_height = state.chat_area_height;
            let (offset, auto_scroll) = state
                .group_scroll_state
                .get(group_id)
                .copied()
                .unwrap_or((0, true));
            let (visible, start) =
                p2p_app::calc_visible_list_items(strings, auto_scroll, offset, usable_height);
            let line_counts: Vec<usize> = strings
                .iter()
                .skip(start)
                .take(visible)
                .map(|m| p2p_app::list_item_lines(m))
                .collect();
            let click_row = usize::from(mouse_row);
            if let Some(rel) = p2p_app::row_to_visible_index(&line_counts, 2, click_row) {
                let actual_idx = start.saturating_add(rel);
                if let Some(peer_id) = state
                    .group_message_peer_ids
                    .get(group_id)
                    .and_then(|ids| ids.get(actual_idx))
                    .and_then(Clone::clone)
                {
                    let idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
                    state.switch_to_tab(idx);
                    p2plog_debug(format!("Opened Peer Info for group sender: {peer_id}"));
                    return true;
                }
            }
            false
        }
        p2p_app::tui_tabs::TabContent::Direct(peer_id) => {
            let idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
            state.switch_to_tab(idx);
            p2plog_debug(format!("Opened Peer Info for DM peer: {peer_id}"));
            true
        }
        p2p_app::tui_tabs::TabContent::Chat => {
            let strings: VecDeque<String> = state.messages.iter().map(|m| m.text.clone()).collect();
            if strings.is_empty() {
                return false;
            }
            // Match render_chat_content: usable height is `chat_area_height`
            // (content block height minus its 2-line border).
            let usable_height = state.chat_area_height;
            let (visible, start) = p2p_app::calc_visible_list_items(
                &strings,
                state.auto_scroll.chat,
                state.chat_scroll_offset,
                usable_height,
            );
            // The chat renderer shows one `ListItem` per message, and ratatui's
            // `List` lays each item out over `list_item_lines` rows (one per
            // newline-segment; long lines are clipped, never width-wrapped).
            // The click mapping uses the same counts so hits land on the exact
            // row a message occupies.
            let line_counts: Vec<usize> = strings
                .iter()
                .skip(start)
                .take(visible)
                .map(|m| p2p_app::list_item_lines(m))
                .collect();
            let click_row = usize::from(mouse_row);
            if let Some(rel) = p2p_app::row_to_visible_index(&line_counts, 2, click_row) {
                let actual_idx = start.saturating_add(rel);
                if let Some(msg) = state.messages.get(actual_idx)
                    && let Some(peer_id) = msg.sender_peer_id.clone()
                {
                    let idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
                    state.switch_to_tab(idx);
                    p2plog_debug(format!("Opened Peer Info for sender: {peer_id}"));
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

/// Open the Peer Info tab for a clickable row on the combined Info tab.
///
/// The Info tab wraps its rows in two independently sized panes, so hit-testing
/// must use the same split and width as `render_settings_content`.
fn handle_settings_row_click(state: &mut AppState, mouse_row: u16, mouse_column: u16) -> bool {
    let render_state = super::render_loop::app_state_to_render_state(state);
    let Some(peer_id) = p2p_app::tui_render::settings_click_peer_target(
        &render_state,
        u16::try_from(state.terminal_width).unwrap_or(u16::MAX),
        mouse_row,
        mouse_column,
    ) else {
        return false;
    };

    let idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
    state.switch_to_tab(idx);
    p2plog_debug(format!("Opened Peer Info from Info tab: {peer_id}"));
    true
}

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
            let pending = usize::from(state.friend_request_prompt.is_some())
                .saturating_add(state.friend_request_queue.len());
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

/// Handles a click on a share row in the read-only Shares tab: the detail pane
/// follows the highlight, mirroring Flutter's list → detail tap-through without
/// opening a second tab. Only the left list pane is interactive; clicks in the
/// read-only detail pane leave the selection alone.
fn handle_share_row_click(state: &mut AppState, row: u16, column: u16) -> bool {
    // Resolve the list pane's right edge with ratatui's own `Layout` so the
    // clickable region matches `render_shares_content`'s 40/60 split exactly.
    let width = u16::try_from(state.terminal_width.max(1)).unwrap_or(u16::MAX);
    let panes = ratatui::layout::Layout::default()
        .direction(ratatui::layout::Direction::Horizontal)
        .constraints([
            ratatui::layout::Constraint::Percentage(40),
            ratatui::layout::Constraint::Percentage(60),
        ])
        .split(ratatui::layout::Rect::new(0, 0, width, 1));
    let list_end = panes
        .first()
        .map_or(0, |pane| pane.x.saturating_add(pane.width));
    if column >= list_end {
        return false;
    }

    let total = state.shares.len();
    if total == 0 {
        return false;
    }
    // Data rows start at global row 2 (tab bar + block border). Match
    // `render_shares_content`: the list has no hint row, so its viewport is
    // `chat_area_height` and its window starts at the current selection.
    let page_height = state.chat_area_height.max(1);
    let selected = state.share_selection.min(total.saturating_sub(1));
    let (start, _end) =
        p2p_app::tui_helpers::peer_table_visible_range(0, Some(selected), total, page_height);
    let share_row = start.saturating_add(usize::from(row).saturating_sub(2));
    if share_row < total {
        state.select_share(share_row);
        return true;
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
