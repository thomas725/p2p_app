use super::state::AppState;

/// Map a wheel notch to the arrow key that drives list selection.
pub(super) fn wheel_selection_key(scroll_dir: &str) -> Option<crossterm::event::KeyCode> {
    match scroll_dir {
        "up" => Some(crossterm::event::KeyCode::Up),
        "down" => Some(crossterm::event::KeyCode::Down),
        _ => None,
    }
}

pub(super) fn compute_new_list_selection(
    key_code: crossterm::event::KeyCode,
    current_selection: usize,
    peer_count: usize,
    page_size: usize,
) -> usize {
    if peer_count == 0 {
        return 0;
    }
    let last = peer_count.saturating_sub(1);
    let page_size = page_size.max(1);
    match key_code {
        crossterm::event::KeyCode::Up => current_selection.saturating_sub(1),
        crossterm::event::KeyCode::Down => current_selection.saturating_add(1).min(last),
        crossterm::event::KeyCode::PageUp => current_selection.saturating_sub(page_size),
        crossterm::event::KeyCode::PageDown => {
            current_selection.saturating_add(page_size).min(last)
        }
        crossterm::event::KeyCode::Home => 0,
        crossterm::event::KeyCode::End => last,
        _ => current_selection,
    }
}

pub(super) fn expected_contacts_page_size(state: &AppState) -> usize {
    state.chat_area_height.saturating_sub(2).max(1)
}

pub(super) fn expected_group_page_size(state: &AppState) -> usize {
    state.chat_area_height.saturating_sub(1).max(1)
}

/// First global row of the DM (bottom) pane, used to route hovered scroll input.
///
/// The top pane starts at row 1 and is `ceil((chat_area_height + 2) / 2)` rows
/// tall, so the bottom pane begins on the following row.
pub(super) const fn dm_pane_first_row(state: &AppState) -> usize {
    state
        .chat_area_height
        .saturating_add(3)
        .saturating_div(2)
        .saturating_add(1)
}

pub(super) fn clear_unread_on_bottom(
    unread: &mut std::collections::HashMap<String, usize>,
    key: &str,
    was_auto_scroll: bool,
    auto_scroll: bool,
) {
    if auto_scroll && !was_auto_scroll {
        unread.remove(key);
    }
}

pub(super) fn handle_scroll_key_for_section(
    key_code: crossterm::event::KeyCode,
    scroll_offset: &mut usize,
    auto_scroll: &mut bool,
    max_offset: usize,
) {
    let Some(action) = p2p_app::tui_helpers::key_code_to_scroll_action(key_code) else {
        return;
    };
    let (new_offset, new_auto) = p2p_app::tui_helpers::handle_scroll_key_for_section(
        action,
        *scroll_offset,
        *auto_scroll,
        max_offset,
    );
    *scroll_offset = new_offset;
    *auto_scroll = new_auto;
}
