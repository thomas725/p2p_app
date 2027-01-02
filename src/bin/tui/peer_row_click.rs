use super::click_handlers::load_dm_messages;
use super::state::AppState;
use p2p_app::p2plog_debug;

pub(in crate::tui) fn handle_peer_row_click(state: &mut AppState, row: u16, req_h: u16) -> bool {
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
        && let Some(peer_id) = contact_row.device_id(&state.contacts)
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
