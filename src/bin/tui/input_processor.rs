use super::call_actions::handle_call_overlay_key;
use super::click_handlers::{handle_mouse_left_click, load_dm_messages};
use super::contact_actions::{
    handle_contacts_action_key, handle_contacts_search_edit, handle_contacts_tab_key,
};
use super::early_out::{
    dismiss_popup, handle_close_dm_tab, handle_esc_key, is_shortcuts_help_key,
    popup_dismissal_feeds_editor,
};
use super::group_actions::create_or_join_group;
use super::main_loop::InputEvent;
use super::main_loop::RenderEvent;
use super::message_actions::{confirm_edit_message, confirm_reaction, handle_quick_reaction_key};
use super::navigation_actions::{
    handle_chat_action_shortcut, handle_clipboard_shortcut, handle_default_input,
    handle_global_navigation, handle_message_selection_key, handle_tab_specific_shortcut,
};
use super::nickname_actions::{
    arm_contact_nickname_edit, confirm_contact_nickname_edit, handle_nickname_submission,
};
use super::peer_lookup_actions::{
    handle_accept_direct_invite_submission, handle_dial_peer_submission,
    handle_peer_lookup_submission,
};
use super::peer_trust_actions::friend_request_last_lookup;
use super::prompt_actions::handle_current_prompt;
use super::scroll_handlers::handle_mouse_scroll;
use super::search_actions::handle_message_search_keys;
use super::settings_actions::{handle_add_network_peer_submission, submit_public_dht_addresses};
use super::share_actions::{
    confirm_add_share_files, confirm_create_share, confirm_share_binding, confirm_share_grant,
    confirm_share_rename, handle_shares_tab_keys,
};
use super::state::SharedState;
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Handles Enter key (send message or multi-line input)
async fn handle_enter_key(
    state: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    shift_held: bool,
    tab_content: p2p_app::tui_tabs::TabContent,
) {
    if shift_held {
        if tab_content.is_input_enabled() {
            state.chat_input.insert_str("\n");
        }
    } else if matches!(tab_content, p2p_app::tui_tabs::TabContent::Contacts) {
        if let Some(peer_id) = state.selected_contact_device_id() {
            load_dm_messages(state, &peer_id);
            let tab_idx = state.open_dm_tab(&peer_id);
            state.switch_to_tab(tab_idx);
            p2plog_debug(format!("Opened DM with peer: {peer_id}"));
        }
    } else if matches!(tab_content, p2p_app::tui_tabs::TabContent::Groups) {
        if let Some(group) = state.group_summaries.get(state.group_selection) {
            let group_id = group.group.group_id.clone();
            let display_name = group.group.display_name.clone();
            super::click_handlers::open_group_chat(state, &group_id, &display_name);
            p2plog_debug(format!("Opened group: {display_name}"));
        }
    } else if let p2p_app::tui_tabs::TabContent::PeerInfo(peer_id) = &tab_content {
        load_dm_messages(state, peer_id);
        let tab_idx = state.open_dm_tab(peer_id);
        state.switch_to_tab(tab_idx);
        p2plog_debug(format!("Opened DM with peer: {peer_id}"));
    } else if tab_content.is_input_enabled() {
        let text: String = state.chat_input.lines().join("\n");
        let trimmed = text.trim_start();
        if trimmed.starts_with("/file ") {
            match parse_file_command(&text) {
                Some(path) => {
                    super::message_handlers::send_file_message(
                        state,
                        swarm_cmd_tx,
                        &path,
                        tab_content,
                    )
                    .await;
                }
                None => state.popup = Some("Usage: /file <path>".to_string()),
            }
        } else if !text.trim().is_empty() {
            super::message_handlers::send_message(state, swarm_cmd_tx, text, None, tab_content)
                .await;
        }
    }
}

/// Pure: parse a `/file` chat command into a path (files lane §12). Comments
/// out of any ordinary message; only an actual `/file <path>` with a non-blank
/// path returns `Some`, everything else stays `None` so it passes through the
/// normal send path.
fn parse_file_command(input: &str) -> Option<String> {
    input
        .trim_start()
        .strip_prefix("/file ")
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
}

/// Processes keyboard input events, returns the exit signal (true = quit).
///
/// Early-out handling (Esc, Ctrl+Q, the device-binding prompt, popup
/// dismissal) happens here before the key is dispatched; the actual dispatch
/// against the active tab lives in [`handle_key_dispatch`].
async fn process_key_event(
    key_event: crossterm::event::KeyEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
) -> bool {
    if key_event
        .modifiers
        .contains(crossterm::event::KeyModifiers::CONTROL)
        && key_event.code == crossterm::event::KeyCode::Char('q')
    {
        p2plog_debug("Exit signal received".to_string());
        return true;
    }

    // Prompt precedence: device-binding > friend request > group leave >
    // message deletion > share deletion > symlink override > live call overlay > popup/Esc.
    if handle_current_prompt(state, &key_event, swarm_cmd_tx, render_tx).await {
        return false;
    }

    // A live call session owns the keys until it resolves: accept/decline a
    // ring, cancel an outgoing call, hang up an active one. Handled before Esc
    // so Esc is a call key here, not the generic dismiss/return-to-chat path.
    let call_active = {
        let s = state.lock().await;
        s.call_session
            .as_ref()
            .is_some_and(p2p_app::CallSession::is_active)
    };
    if call_active {
        handle_call_overlay_key(&key_event, state, swarm_cmd_tx, render_tx).await;
        return false;
    }

    if key_event.code == crossterm::event::KeyCode::Esc {
        handle_esc_key(state, render_tx).await;
        return false;
    }

    let mut s = state.lock().await;

    // Diagnostic: log exactly what crossterm parsed for every input key that
    // touches the Tab/Ctrl+I/Ctrl+P routing, regardless of the kitty flag, so
    // we can tell from the TUI log what the app actually received.
    if matches!(
        key_event.code,
        crossterm::event::KeyCode::Tab
            | crossterm::event::KeyCode::BackTab
            | crossterm::event::KeyCode::Char('i' | 'I' | 'p' | 'P')
    ) {
        p2plog_debug(format!(
            "Key: code={:?} mods={:?}",
            key_event.code, key_event.modifiers
        ));
    }

    // If a popup is open, any key dismisses it (except we still honor exit keys
    // above). Correction keys inside an editor belong to the editor, so they
    // dismiss the validation hint and keep going instead of being swallowed.
    if dismiss_popup(&mut s) && !popup_dismissal_feeds_editor(&key_event, &s) {
        drop(s);
        let _ = render_tx.send(RenderEvent).await;
        return false;
    }

    // `?` opens the modal shortcut table. It is a plain key when no input box
    // owns the keyboard, so prompts/editors/search keep their literal `?`.
    if is_shortcuts_help_key(&key_event) && s.input_mode == p2p_app::InputMode::Chat {
        s.popup = Some(p2p_app::tui_render::shortcuts_help_text().to_string());
        p2plog_debug("Opened shortcut help".to_string());
        drop(s);
        let _ = render_tx.send(RenderEvent).await;
        return false;
    }

    handle_key_dispatch(key_event, &mut s, swarm_cmd_tx).await;
    drop(s);
    let _ = render_tx.send(RenderEvent).await;
    false
}

/// `Ctrl+D` opens the public-ID lookup prompt on the Info tab; `Ctrl+F` sends a
/// signed friend request to the last successfully looked-up peer. Bare `d` stays
/// the multiaddr dial binding; keeping the chords in one helper preserves the
/// main dispatcher's line budget.
async fn handle_info_tab_control_chord(
    key_event: crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    if !is_ctrl || s.is_modal_editor() || !matches!(tab, p2p_app::tui_tabs::TabContent::Settings) {
        return false;
    }
    match key_event.code {
        crossterm::event::KeyCode::Char('d' | 'D') => {
            // A query already in flight owns this chord. Reopening the prompt
            // would clear `pending_peer_lookup` (see `begin_peer_lookup`) and
            // strand the first result, defeating the one-at-a-time guard at
            // submission. `Ctrl+F` stays available: it targets the last
            // successful lookup, not the query currently running.
            if s.pending_peer_lookup.is_some() {
                return true;
            }
            s.begin_peer_lookup("");
            p2plog_debug("Started public peer ID lookup".to_string());
            true
        }
        crossterm::event::KeyCode::Char('f' | 'F') => {
            friend_request_last_lookup(s, swarm_cmd_tx).await;
            true
        }
        crossterm::event::KeyCode::Char('g' | 'G') => {
            match p2p_app::direct_invite::generate_default() {
                Ok(summary) => {
                    s.pending_clipboard.push(summary.invite.clone());
                    s.popup = Some(p2p_app::direct_invite::generated_notice(&summary));
                    p2plog_debug("Generated direct-address invite".to_string());
                }
                Err(err) => {
                    s.popup = Some(p2p_app::fmt::direct_invite_generate_failed_notice(
                        &err.to_string(),
                    ));
                }
            }
            true
        }
        crossterm::event::KeyCode::Char('v' | 'V') => {
            s.begin_accept_direct_invite("");
            p2plog_debug("Started direct-invite accept prompt".to_string());
            true
        }
        _ => false,
    }
}

/// Dispatch a fully-unlocked key event against the active tab.
///
/// Tab lookups and modifier flags are computed once up front; shared
/// terminal-key semantics (Ctrl+I / Ctrl+P vs bare Tab) live with
/// [`super::navigation_actions::handle_global_navigation`]. The match itself
/// only routes to the focused helpers so no single function owns every
/// frontend shortcut.
async fn handle_key_dispatch(
    key_event: crossterm::event::KeyEvent,
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let is_ctrl = key_event
        .modifiers
        .contains(crossterm::event::KeyModifiers::CONTROL);
    let shift_held = key_event
        .modifiers
        .contains(crossterm::event::KeyModifiers::SHIFT);
    let tab = s.dynamic_tabs.tab_index_to_content(s.active_tab);
    let on_contacts = matches!(&tab, p2p_app::tui_tabs::TabContent::Contacts);
    let on_peer_info = matches!(&tab, p2p_app::tui_tabs::TabContent::PeerInfo(_));
    let on_direct = matches!(&tab, p2p_app::tui_tabs::TabContent::Direct(_));
    let on_shares = matches!(&tab, p2p_app::tui_tabs::TabContent::Shares);
    let dm_peer_id = match &tab {
        p2p_app::tui_tabs::TabContent::Direct(peer_id) => Some(peer_id.clone()),
        _ => None,
    };
    let input_enabled = tab.is_input_enabled();

    if handle_info_tab_control_chord(key_event, is_ctrl, &tab, s, swarm_cmd_tx).await {
        return;
    }

    // Message search: `Ctrl+F` opens the query box on chat tabs; once results
    // are shown the overlay owns navigation, Enter (jump) and dismissal.
    if handle_message_search_keys(&key_event, is_ctrl, &tab, s) {
        return;
    }

    // `Ctrl+N` edits the owner-side name this install uses for a user contact.
    // Bare `n` stays the Contacts name-sort shortcut; the modifier keeps the
    // two policies distinct and never steals text from an open editor.
    if handle_contact_nickname_chord(&key_event, is_ctrl, on_contacts, s) {
        return;
    }

    if handle_message_selection_key(&key_event, is_ctrl, &tab, s) {
        return;
    }
    if handle_shares_tab_keys(&key_event, is_ctrl, &tab, s, swarm_cmd_tx) {
        return;
    }
    if handle_global_navigation(&key_event, is_ctrl, on_direct, s).await {
        return;
    }
    if handle_quick_reaction_key(&key_event, s, swarm_cmd_tx).await {
        return;
    }
    if handle_clipboard_shortcut(key_event.code, is_ctrl, s, &tab) {
        return;
    }
    if handle_chat_action_shortcut(key_event.code, is_ctrl, s, &tab) {
        return;
    }

    match key_event.code {
        crossterm::event::KeyCode::Enter => {
            handle_enter_dispatch(s, swarm_cmd_tx, shift_held, tab).await;
        }
        crossterm::event::KeyCode::Char('w') if is_ctrl => {
            if let Some(peer_id) = dm_peer_id.as_deref() {
                super::message_handlers::send_typing(s, swarm_cmd_tx, peer_id, false);
            }
            handle_close_dm_tab(s, &tab);
        }
        // The Contacts search box owns every printable key while it is open, so
        // typing `c`/`e`/`i` edits the query instead of triggering their
        // Contacts actions (checked below).
        crossterm::event::KeyCode::Char(_) | crossterm::event::KeyCode::Backspace
            if !is_ctrl && on_contacts && handle_contacts_search_edit(key_event, s) => {}
        crossterm::event::KeyCode::Char(_)
            if !is_ctrl
                && !s.is_modal_editor()
                && (on_contacts || on_peer_info)
                && handle_contacts_action_key(
                    key_event,
                    is_ctrl,
                    on_contacts,
                    &tab,
                    s,
                    swarm_cmd_tx,
                )
                .await => {}
        crossterm::event::KeyCode::Char(_)
            if !is_ctrl
                && !s.is_modal_editor()
                && (on_peer_info
                    || on_shares
                    || matches!(
                        &tab,
                        p2p_app::tui_tabs::TabContent::Settings
                            | p2p_app::tui_tabs::TabContent::Groups
                            | p2p_app::tui_tabs::TabContent::Log
                    ))
                && handle_tab_specific_shortcut(key_event.code, s, &tab, swarm_cmd_tx) => {}
        // Remaining Contacts-tab keys: `/` opens the search box (which then owns
        // every keystroke, so typing never re-sorts) and anything else is a
        // column-sort shortcut; `e`/`i`/`c` were handled above.
        crossterm::event::KeyCode::Char(_) | crossterm::event::KeyCode::Backspace
            if on_contacts && !s.is_modal_editor() =>
        {
            handle_contacts_tab_key(key_event, is_ctrl, s);
        }
        _ => {
            handle_default_input(
                key_event,
                s,
                swarm_cmd_tx,
                dm_peer_id.as_deref(),
                input_enabled,
            );
        }
    }
}

/// Enter commits whichever editor or prompt is open, or sends the draft.
async fn handle_enter_dispatch(
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    shift_held: bool,
    tab: p2p_app::tui_tabs::TabContent,
) {
    if s.is_searching_contacts() {
        s.end_contact_search(true);
        p2plog_debug("Applied Contacts search".to_string());
    } else if s.is_searching_messages() {
        s.submit_message_search(&tab);
        p2plog_debug("Ran message search".to_string());
    } else if s.is_editing_contact_nickname() {
        confirm_contact_nickname_edit(s);
    } else if s.is_editing_nickname() {
        handle_nickname_submission(s, swarm_cmd_tx).await;
    } else if s.is_editing_message() {
        confirm_edit_message(s);
    } else if s.is_adding_reaction() {
        confirm_reaction(s, swarm_cmd_tx).await;
    } else if s.is_editing_share_grant() {
        confirm_share_grant(s);
    } else if s.is_creating_share() {
        confirm_create_share(s);
    } else if s.is_binding_share() {
        confirm_share_binding(s);
    } else if s.is_adding_share_files() {
        confirm_add_share_files(s);
    } else if s.is_renaming_share_entry() {
        confirm_share_rename(s, swarm_cmd_tx);
    } else if s.is_exporting_location_track() {
        let root = super::location_export::default_export_root();
        super::location_export::submit_location_export(s, &root);
    } else if s.is_creating_group() {
        let name = s.chat_input.lines().join("\n");
        create_or_join_group(s, swarm_cmd_tx, &name).await;
    } else if s.is_dialing_peer() {
        handle_dial_peer_submission(s, swarm_cmd_tx).await;
    } else if s.is_looking_up_peer() {
        handle_peer_lookup_submission(s, swarm_cmd_tx).await;
    } else if s.is_accepting_direct_invite() {
        handle_accept_direct_invite_submission(s);
    } else if s.is_adding_network_peer() {
        handle_add_network_peer_submission(s);
    } else if s.is_editing_public_dht_addresses() {
        submit_public_dht_addresses(s);
    } else {
        handle_enter_key(s, swarm_cmd_tx, shift_held, tab).await;
    }
}

/// Processes mouse input events
async fn process_mouse_event(
    mouse_event: crossterm::event::MouseEvent,
    state: &SharedState,
    render_tx: &mpsc::Sender<RenderEvent>,
) {
    if matches!(
        mouse_event.kind,
        crossterm::event::MouseEventKind::Moved | crossterm::event::MouseEventKind::Drag(_)
    ) {
        // Track the live hover row so wheel-scroll and click routing on split
        // DM tabs target the pane the pointer is actually over. No frame change
        // results from a move alone, so nothing needs re-rendering.
        state.lock().await.last_mouse_row = mouse_event.row;
        return;
    }

    let mut s = state.lock().await;
    let mut should_render = false;

    s.last_mouse_row = mouse_event.row;

    // Mouse ownership mirrors the keyboard precedence: confirmation prompts and
    // a live call swallow every click/wheel so they cannot move tabs, open DMs
    // or scroll a conversation behind the visible overlay.
    if s.has_prompt_or_call_overlay() {
        return;
    }

    // A validation popup is click-to-dismiss even while a modal editor is
    // active; once it is gone the editor owns the pointer just like it owns the
    // keyboard. Contacts search is deliberately not a modal editor, so its
    // click-to-finalize path below stays available.
    let popup_dismissed = matches!(
        mouse_event.kind,
        crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
    ) && dismiss_popup(&mut s);
    if popup_dismissed {
        should_render = true;
    } else if s.is_modal_editor() {
        return;
    } else {
        let tab_content = s.dynamic_tabs.tab_index_to_content(s.active_tab);
        let is_peers_tab = matches!(tab_content, p2p_app::tui_tabs::TabContent::Contacts);
        let peer_id = if let p2p_app::tui_tabs::TabContent::Direct(pid) = &tab_content {
            Some(pid.as_str())
        } else {
            None
        };

        // List tabs move their selection on wheel events through the same
        // handler as arrow keys; message tabs scroll their transcript.
        // `handle_mouse_scroll` decides which applies and returns false for
        // tabs with no wheel behavior (notably Peer Info), so no extra
        // tab-type gate is needed here.
        match mouse_event.kind {
            crossterm::event::MouseEventKind::ScrollUp => {
                should_render = handle_mouse_scroll(&mut s, "up", peer_id);
            }
            crossterm::event::MouseEventKind::ScrollDown => {
                should_render = handle_mouse_scroll(&mut s, "down", peer_id);
            }
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                should_render = handle_mouse_left_click(
                    &mut s,
                    mouse_event.row,
                    mouse_event.column,
                    is_peers_tab,
                );
            }
            _ => {}
        }
    }
    drop(s);
    if should_render {
        let _ = render_tx.send(RenderEvent).await;
    }
}

/// Main input event processor - routes keyboard and mouse events
/// Returns true if exit was requested, false otherwise
pub async fn process_input_event(
    input_event: InputEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
) -> bool {
    match input_event {
        InputEvent::Key(key_event) => {
            process_key_event(key_event, state, swarm_cmd_tx, render_tx).await
        }
        InputEvent::Mouse(mouse_event) => {
            process_mouse_event(mouse_event, state, render_tx).await;
            false
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/unit_bin_tui_input_processor.rs"]
mod tests;

/// `Ctrl+N` on Contacts opens the owner-side contact-nickname editor (bare
/// `n` stays the name sort). Kept as a helper so `handle_key_dispatch` stays
/// inside its line budget.
fn handle_contact_nickname_chord(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    on_contacts: bool,
    s: &mut super::state::AppState,
) -> bool {
    if is_ctrl
        && !s.is_modal_editor()
        && !s.is_searching_contacts()
        && on_contacts
        && matches!(key_event.code, crossterm::event::KeyCode::Char('n' | 'N'))
    {
        arm_contact_nickname_edit(s);
        return true;
    }
    false
}
