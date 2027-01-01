//! Early-out input handling split out of `input_processor`: popup dismissal,
//! the `?` help key, F12 mouse capture and the one-layer-at-a-time Esc unwind.
//!
//! These run before the active tab sees a key. Cancellation state lives on
//! `AppState`; this file only walks it in the documented order.

use super::main_loop::RenderEvent;
use super::state::{AppState, SharedState};
use p2p_app::p2plog_debug;
use p2p_app::tui_tabs::TabContent;
use tokio::sync::mpsc;

/// Pure: flip the mouse capture flag. Returns the new state.
pub(super) const fn flip_mouse_capture_state(state: &mut AppState) -> bool {
    state.env.mouse_capture = !state.env.mouse_capture;
    state.env.mouse_capture
}

/// Pure: dismiss the popup if one is open. Returns true if a popup was dismissed.
pub(super) fn dismiss_popup(state: &mut AppState) -> bool {
    if state.popup.is_some() {
        state.popup = None;
        true
    } else {
        false
    }
}

/// True when a dismissed validation popup should let the key reach its editor.
///
/// A validation hint describes the *previous* commit attempt; typing (or
/// erasing) is the correction, so the first correction key must still edit the
/// text instead of being consumed by the popup. Enter stays popup-owned: with
/// an unchanged invalid editor it only acknowledges the hint, avoiding a
/// redundant failed commit.
pub(super) const fn popup_dismissal_feeds_editor(
    key_event: &crossterm::event::KeyEvent,
    state: &AppState,
) -> bool {
    use crossterm::event::KeyCode;

    state.is_modal_editor()
        && matches!(
            key_event.code,
            KeyCode::Char(_) | KeyCode::Backspace | KeyCode::Delete
        )
}

/// True for a bare `?`; Shift is expected (most layouts type `?` as
/// `Shift+/`) but Ctrl/Alt variants must never steal input.
pub(super) fn is_shortcuts_help_key(key_event: &crossterm::event::KeyEvent) -> bool {
    use crossterm::event::{KeyCode, KeyModifiers};
    key_event.code == KeyCode::Char('?')
        && !key_event.modifiers.contains(KeyModifiers::CONTROL)
        && !key_event.modifiers.contains(KeyModifiers::ALT)
}

/// Toggles mouse capture mode (F12)
pub(super) fn toggle_mouse_capture(state: &mut AppState) {
    use ratatui::crossterm::execute;
    flip_mouse_capture_state(state);
    let mode = if state.env.mouse_capture {
        "enabled"
    } else {
        "disabled"
    };
    p2plog_debug(format!("Mouse capture {mode}"));
    let mut stdout = std::io::stdout();
    let _ = if state.env.mouse_capture {
        execute!(stdout, crossterm::event::EnableMouseCapture)
    } else {
        execute!(stdout, crossterm::event::DisableMouseCapture)
    };
}

/// Handles Ctrl+W (close DM or Peer Info tab).
///
/// Cleanup lives on `AppState` so the mouse close button cannot skip it.
pub(super) fn handle_close_dm_tab(state: &mut AppState, tab_content: &TabContent) {
    state.close_dynamic_tab(tab_content);
}

/// Handles Esc one level at a time: dismiss popup / cancel edit / clear
/// Contacts search / return to broadcast chat.
///
/// Device-binding, friend-request, group-leave and delete prompts own Esc
/// upstream in [`super::prompt_actions`], so they must not be cancelled again
/// here.
pub(super) async fn handle_esc_key(state: &SharedState, render_tx: &mpsc::Sender<RenderEvent>) {
    let mut s = state.lock().await;
    if dismiss_popup(&mut s) {
        p2plog_debug("Dismissed popup".to_string());
        drop(s);
        let _ = render_tx.send(RenderEvent).await;
        return;
    }
    if s.close_message_search() {
        p2plog_debug("Closed message search results".to_string());
    } else if s.is_searching_messages() {
        s.cancel_message_search_editor();
        p2plog_debug("Cancelled message search query".to_string());
    } else if s.cancel_edit_message() {
        p2plog_debug("Cancelled message edit".to_string());
    } else if s.cancel_reaction() {
        p2plog_debug("Cancelled reaction".to_string());
    } else if s.cancel_share_grant() {
        p2plog_debug("Cancelled share grant edit".to_string());
    } else if s.cancel_share_binding() {
        p2plog_debug("Cancelled share folder binding".to_string());
    } else if s.cancel_add_share_files() {
        p2plog_debug("Cancelled share file add".to_string());
    } else if s.cancel_share_rename() {
        p2plog_debug("Cancelled share file rename".to_string());
    } else if s.cancel_create_share() {
        p2plog_debug("Cancelled share creation".to_string());
    } else if s.is_exporting_location_track() {
        s.cancel_export_location_track();
        p2plog_debug("Cancelled location track export".to_string());
    } else if s.is_searching_contacts() {
        s.end_contact_search(false);
        p2plog_debug("Cleared Contacts search".to_string());
    } else if s.is_editing_contact_nickname() {
        s.cancel_contact_nickname_edit();
        p2plog_debug("Cancelled contact nickname edit".to_string());
    } else if s.is_editing_nickname() {
        s.cancel_nickname_edit();
        p2plog_debug("Cancelled nickname edit".to_string());
    } else if s.is_creating_group() {
        s.cancel_group_create();
        p2plog_debug("Cancelled group create/join".to_string());
    } else if s.is_dialing_peer() {
        s.cancel_dial_peer();
        p2plog_debug("Cancelled peer dial".to_string());
    } else if s.is_looking_up_peer() || s.pending_peer_lookup.is_some() {
        s.cancel_peer_lookup();
        p2plog_debug("Cancelled peer lookup".to_string());
    } else if s.is_accepting_direct_invite() {
        s.cancel_accept_direct_invite();
        p2plog_debug("Cancelled direct invite accept".to_string());
    } else if s.is_adding_network_peer() {
        s.cancel_add_network_peer();
        p2plog_debug("Cancelled network peer entry".to_string());
    } else if s.is_editing_public_dht_addresses() {
        s.cancel_public_dht_addresses();
        p2plog_debug("Cancelled public DHT address entry".to_string());
    } else {
        let tab = s.dynamic_tabs.tab_index_to_content(s.active_tab);
        if s.clear_reply(&tab) {
            p2plog_debug("Cleared reply draft".to_string());
        } else if s.clear_message_selection(&tab) {
            p2plog_debug("Cleared message selection".to_string());
        } else {
            s.switch_to_tab(0);
            s.chat_scroll_offset = 0;
            s.auto_scroll.chat = true;
            s.mark_broadcast_viewed();
            p2plog_debug("Returned to Broadcast Chat (Esc)".to_string());
        }
    }
    drop(s);
    let _ = render_tx.send(RenderEvent).await;
}
