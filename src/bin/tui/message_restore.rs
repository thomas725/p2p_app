use super::state::AppState;

pub(super) fn restore_chat_input(state: &mut AppState, text: &str) {
    let mut input = ratatui_textarea::TextArea::new(text.split('\n').map(String::from).collect());
    input.move_cursor(ratatui_textarea::CursorMove::Bottom);
    input.move_cursor(ratatui_textarea::CursorMove::End);
    state.chat_input = input;
}

pub(super) fn restore_unsent_dm(state: &mut AppState, peer_id: &str, text: &str) {
    if let (Some(messages), Some(ids), Some(db_ids)) = (
        state.dm_messages.get_mut(peer_id),
        state.dm_message_ids.get_mut(peer_id),
        state.dm_message_db_ids.get_mut(peer_id),
    ) {
        messages.pop_back();
        ids.pop_back();
        db_ids.pop_back();
    }
    state
        .invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()));
    restore_chat_input(state, text);
}

pub(super) fn restore_unsent_group(state: &mut AppState, group_id: &str, text: &str) {
    if let (Some(messages), Some(ids), Some(db_ids)) = (
        state.group_messages.get_mut(group_id),
        state.group_message_ids.get_mut(group_id),
        state.group_message_db_ids.get_mut(group_id),
    ) {
        messages.pop_back();
        ids.pop_back();
        db_ids.pop_back();
    }
    if let Some(peer_ids) = state.group_message_device_ids.get_mut(group_id) {
        peer_ids.pop_back();
    }
    state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::GroupChat(
        group_id.to_string(),
    ));
    restore_chat_input(state, text);
}

pub(super) fn restore_unsent_broadcast(state: &mut AppState, text: &str) {
    state.messages.pop_back();
    state.message_ids.pop_back();
    state.message_db_ids.pop_back();
    state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Chat);
    restore_chat_input(state, text);
}
