use super::state::AppState;
use p2p_app::p2plog_debug;
use std::collections::VecDeque;

pub(super) fn handle_message_click(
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
                    .group_message_device_ids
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
