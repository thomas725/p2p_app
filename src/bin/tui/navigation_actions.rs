//! Navigation and composer shortcut routing split out of `input_processor`:
//! terminal-level keys (Tab/arrows/F12), clipboard ownership, chat composer
//! chords, per-tab shortcuts and the fall-through text-editor feed.
//!
//! These helpers only map keys; every effect delegates to `p2p_app` or a
//! sibling action module.

use super::early_out::toggle_mouse_capture;
use super::group_actions::handle_groups_key;
use super::message_actions::{
    arm_delete_prompt, arm_edit_prompt, open_target_attachment, open_target_location,
};
use super::nickname_actions::handle_nickname_key;
use super::peer_lookup_actions::handle_peer_info_control_chord;
use super::scroll_handlers::{handle_navigation_key, handle_scroll_key};
use super::settings_actions::handle_settings_shortcut;
use super::share_actions::handle_shares_tab_shortcut;
use super::state::AppState;
use p2p_app::tui_tabs::TabContent;
use p2p_app::{InputMode, SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Move the explicit transcript cursor on chat tabs (`Ctrl+Up`/`Ctrl+Down`).
///
/// Bare arrows still scroll the hovered section; the modifier is what selects a
/// message. Modal editors keep their own caret, so the chord is only active in
/// plain chat mode. The key is consumed on chat tabs even with an empty
/// transcript, keeping it away from the generic scroll handler.
pub(super) fn handle_message_selection_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &TabContent,
    s: &mut AppState,
) -> bool {
    use crossterm::event::KeyCode;

    if !is_ctrl
        || s.is_modal_editor()
        || !matches!(
            tab,
            TabContent::Chat | TabContent::Direct(_) | TabContent::GroupChat(_)
        )
    {
        return false;
    }
    let delta = match key_event.code {
        KeyCode::Up => -1,
        KeyCode::Down => 1,
        _ => return false,
    };
    s.move_message_selection(tab, delta);
    super::scroll_handlers::reveal_message_selection(s, tab);
    p2plog_debug("Moved message selection".to_string());
    true
}

/// Terminal-level keys: the Peer Info control chords, tab cycling, scrolling
/// and F12's mouse-capture toggle. Returns `true` when the key was consumed.
pub(super) async fn handle_global_navigation(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    on_direct: bool,
    s: &mut AppState,
) -> bool {
    let editing = s.is_modal_editor();
    match key_event.code {
        // Ctrl+P is universal: it opens the active tab's Peer Info target when
        // there is one and is consumed everywhere (never literal 'p' text).
        crossterm::event::KeyCode::Char('p') if !editing && is_ctrl => {
            handle_peer_info_control_chord(key_event, s);
            return true;
        }
        // Ctrl+I stays Direct-only and kitty-only. On other tabs it falls
        // through to the chat-input branch, as before.
        crossterm::event::KeyCode::Char('i') if !editing && is_ctrl && on_direct => {
            handle_peer_info_control_chord(key_event, s);
            return true;
        }
        crossterm::event::KeyCode::BackTab => {
            if !editing {
                handle_navigation_key(key_event.code, s).await;
            }
            return true;
        }
        // Tab carries two meanings: bare Tab cycles tabs on every terminal (a
        // bare 0x09 — Ctrl+I collapses to the same byte on non-kitty terminals,
        // but there Ctrl+P is the distinct Peer Info binding instead, so Tab is
        // always free to cycle). Tab+CONTROL is the CSI-u spelling of Ctrl+I on
        // terminals that send it as an explicitly-modified Tab; it is a no-op.
        crossterm::event::KeyCode::Tab => {
            if editing {
                // A prompt keeps the keyboard: cycling tabs here would leave
                // the prompt armed on a different tab, where Enter can commit
                // it with no visible input box.
                return true;
            }
            if is_ctrl {
                p2plog_debug("Ctrl+I (Tab+CONTROL) ignored: no-op on this tab".to_string());
            } else {
                handle_navigation_key(key_event.code, s).await;
            }
            return true;
        }
        crossterm::event::KeyCode::Up
        | crossterm::event::KeyCode::Down
        | crossterm::event::KeyCode::PageUp
        | crossterm::event::KeyCode::PageDown
        | crossterm::event::KeyCode::Home
        | crossterm::event::KeyCode::End => {
            if !editing {
                handle_scroll_key(key_event.code, s).await;
            }
            return true;
        }
        crossterm::event::KeyCode::F(12) => {
            toggle_mouse_capture(s);
            return true;
        }
        _ => {}
    }
    false
}

/// `Ctrl+C` clipboard ownership, shared by chat tabs and the Log tab so the
/// policy lives in one place: copy the targeted rendered message on a chat tab
/// (newest if none selected, the same row `Ctrl+R`/`Ctrl+Y` target), or every
/// log line on the Log tab —
/// Flutter's "Copy All". Raw mode delivers `Ctrl+C` as a key event, not SIGINT,
/// and the render loop emits queued sequences after the frame so stdout stays
/// single-threaded. Returns `true` when the key was consumed.
pub(super) fn handle_clipboard_shortcut(
    code: crossterm::event::KeyCode,
    is_ctrl: bool,
    s: &mut AppState,
    tab: &TabContent,
) -> bool {
    if !is_ctrl || code != crossterm::event::KeyCode::Char('c') {
        return false;
    }
    match tab {
        TabContent::Log => {
            if let Some(payload) = p2p_app::clipboard::copy_all_logs(&p2p_app::get_tui_logs()) {
                s.pending_clipboard.push(payload);
                s.popup = Some(p2p_app::fmt::logs_copied_notice().to_string());
                p2plog_debug("Copied all logs to clipboard".to_string());
            } else {
                s.popup = Some(p2p_app::fmt::logs_nothing_to_copy_notice().to_string());
            }
            true
        }
        TabContent::Chat | TabContent::Direct(_) | TabContent::GroupChat(_)
            if s.input_mode == InputMode::Chat =>
        {
            if let Some(line) = s.target_message_line(tab) {
                s.pending_clipboard.push(line);
                s.popup = Some(p2p_app::fmt::message_copied_notice().to_string());
                p2plog_debug("Copied message to clipboard".to_string());
            } else {
                s.popup = Some(p2p_app::fmt::no_message_to_copy_notice().to_string());
            }
            true
        }
        // Keep `c` available to the tab's own shortcuts (and to text editors)
        // everywhere else.
        _ => false,
    }
}

/// Chat composer actions that must not consume a bare printable key.
/// Returns `true` when the key was consumed.
pub(super) fn handle_chat_action_shortcut(
    code: crossterm::event::KeyCode,
    is_ctrl: bool,
    s: &mut AppState,
    tab: &TabContent,
) -> bool {
    let in_chat = s.input_mode == InputMode::Chat
        && matches!(
            tab,
            TabContent::Chat | TabContent::Direct(_) | TabContent::GroupChat(_)
        );
    if !in_chat {
        return false;
    }
    match code {
        // `Ctrl+R` captures the selected replyable row (newest if none
        // selected) as this conversation's reply draft; `Esc` clears it, and
        // sending consumes it.
        crossterm::event::KeyCode::Char('r') if is_ctrl => {
            if let Some(reply) = s.begin_reply(tab) {
                p2plog_debug(format!("Replying to {}", reply.msg_id));
            }
        }
        // `Delete` arms local-only deletion of the selected sent row (newest
        // sent if none selected). Text editors and the Contacts/Settings/Groups
        // tabs don't own a message queue, so the key is a no-op there.
        crossterm::event::KeyCode::Delete => arm_delete_prompt(s, tab),
        // `Ctrl+E` opens the local-edit editor for the selected sent row
        // (newest sent if none selected). A bare printable key would swallow
        // the letter while composing.
        crossterm::event::KeyCode::Char('e') if is_ctrl => arm_edit_prompt(s, tab),
        // `Ctrl+Y` opens the shared emoji editor for a reaction on the selected
        // row (newest if none selected) in a chat (US-008). Any message with a
        // stable wire id can be reacted to, incoming rows included, unlike
        // local edit/delete.
        crossterm::event::KeyCode::Char('y') if is_ctrl => {
            if s.begin_reaction(tab) {
                p2plog_debug("Reaction editor opened".to_string());
            } else {
                s.popup = Some("No message to react to in this conversation".to_string());
            }
        }
        // `Ctrl+O` opens the selected row's downloaded attachment (the newest
        // row carrying one when no cursor is armed), matching Flutter's
        // tappable attachment chip. Bare `o` is a Settings toggle, so the
        // modifier keeps the chat composer untouched.
        crossterm::event::KeyCode::Char('o') if is_ctrl => open_target_attachment(s, tab),
        // `Ctrl+G` opens the selected row's canonical map URL (the newest
        // location row when no cursor is armed), matching Flutter's tappable
        // "Open map" link. `Ctrl+M` is deliberately avoided: ordinary terminals
        // send it as Enter, so it could never be a reliable chat shortcut.
        crossterm::event::KeyCode::Char('g') if is_ctrl => open_target_location(s, tab),
        // `Ctrl+L` arms a one-device `from;to` export on a Direct tab. The
        // device id is captured in the prompt, so switching tabs cannot mix
        // tracks from two devices of the same account.
        crossterm::event::KeyCode::Char('l') if is_ctrl => {
            super::location_export::arm_export_prompt(s, tab);
        }
        // `Ctrl+X` exports the active conversation as text (broadcast, DM or
        // group scope from the tab); the file name and body are Rust-owned.
        crossterm::event::KeyCode::Char('x') if is_ctrl => {
            super::transcript_export::export_active_conversation(s, tab);
        }
        // `Ctrl+C` is owned by `handle_clipboard_shortcut`, which runs first so
        // it can also serve the Log tab without this function's chat-only guard.
        _ => return false,
    }
    true
}

/// Shortcuts owned by Peer Info, Settings, Groups, Shares and Log (in that
/// order of precedence). Returns `true` when the key was consumed.
pub(super) fn handle_tab_specific_shortcut(
    code: crossterm::event::KeyCode,
    s: &mut AppState,
    tab: &TabContent,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    if s.is_modal_editor() {
        return false;
    }
    if matches!(tab, TabContent::Shares) && handle_shares_tab_shortcut(code, s, swarm_cmd_tx) {
        return true;
    }
    match code {
        crossterm::event::KeyCode::Char('n')
            if !s.is_editing_nickname() && matches!(tab, TabContent::PeerInfo(_)) =>
        {
            handle_nickname_key(s, tab);
            true
        }
        crossterm::event::KeyCode::Char(c)
            if !s.is_dialing_peer()
                && !s.is_adding_network_peer()
                && !s.is_editing_public_dht_addresses()
                && matches!(tab, TabContent::Settings) =>
        {
            handle_settings_shortcut(c, s);
            true
        }
        crossterm::event::KeyCode::Char(c)
            if !s.is_editing_nickname()
                && !s.is_creating_group()
                && matches!(tab, TabContent::Groups) =>
        {
            handle_groups_key(c, s);
            true
        }
        // `c` clears the in-memory log buffer on the Log tab, mirroring
        // Flutter's Log-tab "Clear" action. The Log tab has no input box, so
        // the key is free here; no log line is pushed after clearing so the
        // pane is visibly empty (matching Flutter's "No logs yet" state).
        crossterm::event::KeyCode::Char('c') if matches!(tab, TabContent::Log) => {
            p2p_app::clear_tui_logs();
            s.log_scroll_offset = 0;
            s.auto_scroll.log = true;
            true
        }
        _ => false,
    }
}

/// Unclaimed keys feed the active text editor, with the typing indicator on
/// DM tabs.
pub(super) fn handle_default_input(
    key_event: crossterm::event::KeyEvent,
    s: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    dm_peer_id: Option<&str>,
    input_enabled: bool,
) {
    // A revoke confirmation shows the highlighted grant's id but never edits
    // it: Enter commits the stored target, so stray keys cannot retarget it.
    if input_enabled || (s.is_modal_editor() && !s.is_revoking_share_grant()) {
        s.chat_input.input(key_event);
        if input_enabled
            && s.input_mode == InputMode::Chat
            && matches!(
                key_event.code,
                crossterm::event::KeyCode::Char(_)
                    | crossterm::event::KeyCode::Backspace
                    | crossterm::event::KeyCode::Delete
            )
            && let Some(peer_id) = dm_peer_id
        {
            let composing = !s.chat_input.lines().join("\n").trim().is_empty();
            super::message_handlers::send_typing(s, swarm_cmd_tx, peer_id, composing);
        }
    }
}
